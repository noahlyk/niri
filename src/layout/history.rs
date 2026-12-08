//! Undo and redo for arrangement and focus (`undo-layout`, `redo-layout`).
//!
//! A snapshot records which windows sit where and what has focus, never window contents.
//! Opening and closing windows cannot be undone: those windows are left out of comparisons.

use super::scrolling::SavedColumn;
use super::workspace::WorkspaceId;
use super::{ActivateWindow, Layout, LayoutElement, MonitorSet};

/// How many steps back are kept.
const DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
struct SavedWorkspace<Id> {
    id: WorkspaceId,
    output: String,
    idx: usize,
    columns: Vec<SavedColumn<Id>>,
    floating: Vec<Id>,
}

#[derive(Debug, Clone)]
pub struct Snapshot<Id> {
    /// Workspaces that have windows.
    workspaces: Vec<SavedWorkspace<Id>>,
    /// The workspace each output shows.
    shown: Vec<(String, WorkspaceId)>,
    output: Option<String>,
    focus: Option<Id>,
}

impl<Id: Clone + PartialEq> Snapshot<Id> {
    fn windows(&self) -> impl Iterator<Item = &Id> {
        self.workspaces.iter().flat_map(|ws| {
            ws.columns
                .iter()
                .flat_map(|col| col.windows.iter())
                .chain(ws.floating.iter())
        })
    }

    fn has(&self, id: &Id) -> bool {
        self.windows().any(|other| other == id)
    }

    /// Whether the windows present in both snapshots are arranged and focused differently.
    pub(super) fn differs(&self, other: &Self) -> bool {
        let same_windows =
            self.windows().all(|id| other.has(id)) && other.windows().all(|id| self.has(id));

        let arrangement = |snapshot: &Self, against: &Self| {
            let mut rv: Vec<_> = snapshot
                .workspaces
                .iter()
                .filter_map(|ws| {
                    let columns: Vec<_> = ws
                        .columns
                        .iter()
                        .filter_map(|col| {
                            let mut col = col.clone();
                            col.windows.retain(|id| against.has(id));
                            (!col.windows.is_empty()).then_some(col)
                        })
                        .collect();
                    let floating: Vec<_> = ws
                        .floating
                        .iter()
                        .filter(|id| against.has(id))
                        .cloned()
                        .collect();
                    (!columns.is_empty() || !floating.is_empty())
                        .then_some((ws.id, columns, floating))
                })
                .collect();
            // Which monitor lists first is not part of the arrangement.
            rv.sort_by_key(|(id, _, _)| id.get());
            rv
        };

        let ours = arrangement(self, other);
        let theirs = arrangement(other, self);
        let moved = ours.len() != theirs.len()
            || ours.iter().zip(&theirs).any(|(a, b)| {
                // Floating windows get reordered when raised, so compare them as a set.
                a.0 != b.0
                    || a.1 != b.1
                    || a.2.len() != b.2.len()
                    || !a.2.iter().all(|id| b.2.contains(id))
            });
        if moved {
            return true;
        }

        if same_windows {
            self.focus != other.focus || self.shown != other.shown || self.output != other.output
        } else {
            // A window opened or closed: focus moving because of that is not a step.
            match (&self.focus, &other.focus) {
                (Some(a), Some(b)) => a != b && other.has(a) && self.has(b),
                _ => false,
            }
        }
    }
}

#[derive(Debug)]
pub struct History<Id> {
    current: Option<Snapshot<Id>>,
    back: Vec<Snapshot<Id>>,
    forward: Vec<Snapshot<Id>>,
}

impl<Id> Default for History<Id> {
    fn default() -> Self {
        Self {
            current: None,
            back: Vec::new(),
            forward: Vec::new(),
        }
    }
}

impl<Id: Clone + PartialEq> History<Id> {
    /// Notes the layout as it is now, keeping the previous one as a step if it differs.
    pub fn record(&mut self, now: Snapshot<Id>) {
        if let Some(previous) = self.current.take() {
            if previous.differs(&now) {
                if self.back.len() == DEPTH {
                    self.back.remove(0);
                }
                self.back.push(previous);
                self.forward.clear();
            }
        }
        self.current = Some(now);
    }

    /// Goes one step back (or forward again). Returns whether anything changed.
    pub fn step<W: LayoutElement<Id = Id>>(&mut self, layout: &mut Layout<W>, redo: bool) -> bool {
        // Changes not recorded yet count as a step of their own.
        self.record(layout.snapshot());

        loop {
            let (from, to) = if redo {
                (&mut self.forward, &mut self.back)
            } else {
                (&mut self.back, &mut self.forward)
            };
            let Some(target) = from.pop() else {
                return false;
            };

            layout.restore(&target);
            let now = layout.snapshot();
            // A step that only concerned windows that are gone changes nothing: skip it.
            if let Some(previous) = self.current.take() {
                if previous.differs(&now) {
                    to.push(previous);
                    self.current = Some(now);
                    return true;
                }
            }
            self.current = Some(now);
        }
    }
}

impl<W: LayoutElement> Layout<W> {
    pub fn snapshot(&self) -> Snapshot<W::Id> {
        let mut rv = Snapshot {
            workspaces: Vec::new(),
            shown: Vec::new(),
            output: self.active_output().map(|output| output.name()),
            focus: self.focus().map(|win| win.id().clone()),
        };

        for mon in self.monitors() {
            let output = mon.output_name().clone();
            rv.shown
                .push((output.clone(), mon.active_workspace_ref().id()));

            for (idx, ws) in mon.workspaces.iter().enumerate() {
                if !ws.has_windows() {
                    continue;
                }
                rv.workspaces.push(SavedWorkspace {
                    id: ws.id(),
                    output: output.clone(),
                    idx,
                    columns: ws.saved_columns(),
                    floating: ws
                        .windows()
                        .map(|win| win.id())
                        .filter(|id| ws.is_floating(id))
                        .cloned()
                        .collect(),
                });
            }
        }

        rv
    }

    /// Puts windows and focus back as in the snapshot, as far as the windows still exist.
    pub fn restore(&mut self, target: &Snapshot<W::Id>) {
        // Workspaces that emptied out were removed; they come back under a new id.
        let mut recreated: Vec<(WorkspaceId, WorkspaceId)> = Vec::new();

        for saved in &target.workspaces {
            let tiled = saved.columns.iter().flat_map(|col| col.windows.iter());
            let windows = tiled
                .map(|id| (id, false))
                .chain(saved.floating.iter().map(|id| (id, true)));

            for (id, floating) in windows {
                let Some(from) = self.workspace_of(id) else {
                    continue;
                };
                let wanted = recreated
                    .iter()
                    .find(|(old, _)| *old == saved.id)
                    .map_or(saved.id, |(_, new)| *new);

                if from != wanted {
                    let Some(to) = self.move_window_to_saved(id, wanted, saved) else {
                        continue;
                    };
                    if to != wanted {
                        recreated.push((saved.id, to));
                    }
                }
                self.set_window_floating(Some(id), floating);
            }
        }

        for saved in &target.workspaces {
            let id = recreated
                .iter()
                .find(|(old, _)| *old == saved.id)
                .map_or(saved.id, |(_, new)| *new);
            if let Some(ws) = self.workspaces_mut().find(|ws| ws.id() == id) {
                ws.restore_columns(&saved.columns);
            }
        }

        if let MonitorSet::Normal { monitors, .. } = &mut self.monitor_set {
            for (output, shown) in &target.shown {
                let shown = recreated
                    .iter()
                    .find(|(old, _)| old == shown)
                    .map_or(*shown, |(_, new)| *new);
                let Some(mon) = monitors.iter_mut().find(|mon| mon.output_name() == output) else {
                    continue;
                };
                if let Some(idx) = mon.workspaces.iter().position(|ws| ws.id() == shown) {
                    mon.activate_workspace(idx);
                }
            }
        }

        if let Some(output) = target.output.as_ref() {
            let output = self
                .monitors()
                .find(|mon| mon.output_name() == output)
                .map(|mon| mon.output().clone());
            if let Some(output) = output {
                self.focus_output(&output);
            }
        }
        if let Some(id) = &target.focus {
            if self.workspace_of(id).is_some() {
                self.activate_window(id);
            }
        }

        // Moving windows about can leave unnamed workspaces empty. A running workspace
        // switch cleans up by itself when it ends.
        if let MonitorSet::Normal { monitors, .. } = &mut self.monitor_set {
            for mon in monitors {
                if mon.workspace_switch.is_none() {
                    mon.clean_up_workspaces();
                }
            }
        }
    }

    fn workspace_of(&self, id: &W::Id) -> Option<WorkspaceId> {
        self.monitors()
            .flat_map(|mon| mon.workspaces.iter())
            .find(|ws| ws.has_window(id))
            .map(|ws| ws.id())
    }

    /// Moves a window to the workspace with this id, recreating it where it was if it is gone.
    /// Returns the id of the workspace the window ended up on.
    fn move_window_to_saved(
        &mut self,
        window: &W::Id,
        wanted: WorkspaceId,
        saved: &SavedWorkspace<W::Id>,
    ) -> Option<WorkspaceId> {
        let MonitorSet::Normal { monitors, .. } = &mut self.monitor_set else {
            return None;
        };

        let existing = monitors.iter().find_map(|mon| {
            let idx = mon.workspaces.iter().position(|ws| ws.id() == wanted)?;
            Some((mon.output().clone(), idx, wanted))
        });
        let (output, idx, id) = match existing {
            Some(found) => found,
            None => {
                let mon = monitors
                    .iter_mut()
                    .find(|mon| *mon.output_name() == saved.output)?;
                // The last workspace is always an empty one, so never go past it.
                let idx = saved.idx.min(mon.workspaces.len() - 1);
                mon.add_workspace_at(idx);
                (mon.output().clone(), idx, mon.workspaces[idx].id())
            }
        };

        let same_monitor = monitors
            .iter()
            .any(|mon| mon.output() == &output && mon.has_window(window));
        if same_monitor {
            self.move_to_workspace(Some(window), idx, ActivateWindow::No);
        } else {
            self.move_to_output(Some(window), &output, Some(idx), ActivateWindow::No);
        }
        Some(id)
    }
}

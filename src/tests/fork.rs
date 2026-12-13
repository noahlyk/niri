//! Behaviour this fork adds. The weekly upstream merge only lands if these still pass.

use niri_config::{Action, Config, WorkspaceReference};
use smithay::backend::input::InputTime;
use smithay::utils::Point;
use wayland_client::protocol::wl_surface::WlSurface;

use super::client::ClientId;
use super::*;
use crate::utils::with_toplevel_role;

fn fixture() -> (Fixture, ClientId) {
    fixture_with("")
}

/// The fork's usual test setup, with extra lines in `input {}`.
fn fixture_with(input: &str) -> (Fixture, ClientId) {
    let mut config = format!("input {{ auto-master; {input} }}");
    config += r#"

        workspace "one"
        workspace "two"
    "#;
    let config = Config::parse_mem(&config).unwrap();
    let mut f = Fixture::with_config(config);
    f.add_output(1, (1920, 1080));
    let id = f.add_client();
    (f, id)
}

fn refresh(f: &mut Fixture) {
    f.state.server.dispatch();
}

fn open(f: &mut Fixture, id: ClientId, name: &str) -> WlSurface {
    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    window.set_title(name);
    window.xdg_toplevel.set_app_id(name.to_owned());
    window.commit();
    f.roundtrip(id);
    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.ack_last_and_commit();
    f.double_roundtrip(id);
    refresh(f);
    surface
}

fn act(f: &mut Fixture, action: Action) {
    f.niri_state().do_action(action, false, InputTime::now());
    refresh(f);
}

/// Titles of the active workspace's tiled windows by column, `*` marking the focused one.
fn columns(f: &mut Fixture) -> String {
    let layout = &f.niri().layout;
    let active = layout.active_workspace().unwrap().id();
    let focused = layout.focus().map(|mapped| mapped.id());
    let mut found = Vec::new();
    layout.with_windows(|mapped, _, workspace, window_layout| {
        if workspace != Some(active) {
            return;
        }
        let title = with_toplevel_role(mapped.toplevel(), |role| role.title.clone());
        let mark = if focused == Some(mapped.id()) {
            "*"
        } else {
            ""
        };
        let column = window_layout.pos_in_scrolling_layout.unwrap().0;
        found.push((column, format!("{}{mark}", title.unwrap())));
    });
    found.sort();
    let names: Vec<String> = found.into_iter().map(|(_, name)| name).collect();
    names.join(" ")
}

fn id_of(f: &mut Fixture, name: &str) -> u64 {
    let mut found = None;
    f.niri().layout.with_windows(|mapped, _, _, _| {
        let title = with_toplevel_role(mapped.toplevel(), |role| role.title.clone());
        if title.as_deref() == Some(name) {
            found = Some(mapped.id().get());
        }
    });
    found.unwrap()
}

#[test]
fn auto_master_promotes_picks_but_not_navigation() {
    let (mut f, id) = fixture();
    open(&mut f, id, "a");
    open(&mut f, id, "b");
    open(&mut f, id, "c");
    assert_eq!(columns(&mut f), "c* b a", "a new window becomes the master");

    act(&mut f, Action::FocusColumnRight);
    assert_eq!(columns(&mut f), "c b* a", "navigation leaves columns alone");

    let a = id_of(&mut f, "a");
    act(&mut f, Action::FocusWindow(a));
    assert_eq!(columns(&mut f), "a* c b", "picking a window promotes it");

    act(&mut f, Action::ToggleAutoMaster);
    let b = id_of(&mut f, "b");
    act(&mut f, Action::FocusWindow(b));
    assert_eq!(columns(&mut f), "a c b*", "paused");
}

#[test]
fn master_column_actions() {
    let (mut f, id) = fixture();
    open(&mut f, id, "a");
    open(&mut f, id, "b");
    open(&mut f, id, "c");

    act(&mut f, Action::ToggleMaster);
    assert_eq!(
        columns(&mut f),
        "b* c a",
        "on the master: swap with the second"
    );

    act(&mut f, Action::FocusColumnRight);
    act(&mut f, Action::ToggleMaster);
    assert_eq!(columns(&mut f), "c* b a", "elsewhere: become the master");

    act(&mut f, Action::SendColumn(3));
    assert_eq!(columns(&mut f), "b* a c");

    act(&mut f, Action::PromoteColumn(3));
    assert_eq!(columns(&mut f), "c* b a");
}

#[test]
fn workspace_actions_land_on_the_master() {
    let (mut f, id) = fixture();
    open(&mut f, id, "a");
    open(&mut f, id, "b");

    let two = WorkspaceReference::Name("two".to_owned());
    act(&mut f, Action::MoveColumnToWorkspaceMaster(two));
    assert_eq!(columns(&mut f), "b*");

    act(&mut f, Action::FocusNamedWorkspaceNext);
    assert_eq!(
        columns(&mut f),
        "a*",
        "wraps back to the first named workspace"
    );

    act(&mut f, Action::MoveColumnToNamedWorkspacePrevious);
    assert_eq!(columns(&mut f), "a* b");

    let two = WorkspaceReference::Name("two".to_owned());
    let one = WorkspaceReference::Name("one".to_owned());
    act(&mut f, Action::FocusColumnRight);
    act(&mut f, Action::FocusWorkspaceMaster(one, false));
    act(&mut f, Action::FocusWorkspaceMaster(two, false));
    assert_eq!(columns(&mut f), "a* b");
}

#[test]
fn focus_or_spawn_focuses_an_existing_window() {
    let (mut f, id) = fixture();
    open(&mut f, id, "notes");
    open(&mut f, id, "b");

    let command = vec!["notes".to_owned(), "this-must-not-be-spawned".to_owned()];
    act(&mut f, Action::FocusOrSpawn(command));
    assert_eq!(
        columns(&mut f),
        "notes* b",
        "it is a pick: promoted like any other"
    );
}

#[test]
fn undo_layout_steps_back_through_focus_and_order() {
    let (mut f, id) = fixture();
    open(&mut f, id, "a");
    open(&mut f, id, "b");
    open(&mut f, id, "c");
    assert_eq!(columns(&mut f), "c* b a");

    act(&mut f, Action::FocusColumnRight);
    let a = id_of(&mut f, "a");
    act(&mut f, Action::FocusWindow(a));
    assert_eq!(
        columns(&mut f),
        "a* c b",
        "focus and auto-master are one step"
    );

    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "c b* a");
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "c* b a");

    act(&mut f, Action::RedoLayout);
    assert_eq!(columns(&mut f), "c b* a");
    act(&mut f, Action::RedoLayout);
    assert_eq!(columns(&mut f), "a* c b");
}

#[test]
fn undo_layout_regroups_columns() {
    let (mut f, id) = fixture();
    open(&mut f, id, "a");
    open(&mut f, id, "b");
    open(&mut f, id, "c");

    act(&mut f, Action::ConsumeWindowIntoColumn);
    assert_eq!(columns(&mut f), "b c* a", "b joined c's column");
    let stacked = |f: &mut Fixture| {
        f.niri()
            .layout
            .active_workspace()
            .unwrap()
            .windows()
            .count()
    };
    assert_eq!(stacked(&mut f), 3);

    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "c* b a");
    act(&mut f, Action::RedoLayout);
    assert_eq!(columns(&mut f), "b c* a");
}

#[test]
fn undo_layout_brings_a_column_back_from_another_workspace() {
    let (mut f, id) = fixture();
    open(&mut f, id, "a");
    open(&mut f, id, "b");

    act(
        &mut f,
        Action::MoveColumnToWorkspace(WorkspaceReference::Name("two".into()), true),
    );
    assert_eq!(columns(&mut f), "b*");

    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "b* a");
    act(&mut f, Action::RedoLayout);
    assert_eq!(columns(&mut f), "b*");
}

#[test]
fn undo_layout_ignores_windows_that_closed() {
    let (mut f, id) = fixture();
    open(&mut f, id, "a");
    let b = open(&mut f, id, "b");
    open(&mut f, id, "c");
    act(&mut f, Action::SendColumn(3));
    assert_eq!(columns(&mut f), "b* a c");

    let window = f.client(id).window(&b);
    window.attach_null();
    window.commit();
    f.double_roundtrip(id);
    refresh(&mut f);

    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "c* a");
}

#[test]
fn undo_layout_brings_a_column_back_from_another_monitor() {
    let (mut f, id) = fixture();
    f.add_output(2, (1920, 1080));
    open(&mut f, id, "a");
    open(&mut f, id, "b");

    act(&mut f, Action::MoveColumnToMonitorRight);
    assert_eq!(columns(&mut f), "b*");

    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "b* a");
    act(&mut f, Action::RedoLayout);
    assert_eq!(columns(&mut f), "b*");
}

/// Two rearrangements with focus wandering between them.
fn wander(f: &mut Fixture, id: ClientId) {
    open(f, id, "a");
    open(f, id, "b");
    open(f, id, "c");
    act(f, Action::SendColumn(3));
    assert_eq!(columns(f), "b* a c");
    act(f, Action::FocusColumnRight);
    act(f, Action::FocusColumnRight);
    assert_eq!(columns(f), "b a c*");
}

#[test]
fn undo_focus_each_goes_back_one_focus_change_at_a_time() {
    let (mut f, id) = fixture_with(r#"undo-focus "each";"#);
    wander(&mut f, id);
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "b a* c");
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "b* a c");
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "c* b a");
}

#[test]
fn undo_focus_merge_makes_a_run_of_focus_changes_one_step() {
    let (mut f, id) = fixture_with(r#"undo-focus "merge";"#);
    wander(&mut f, id);
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "b* a c");
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "c* b a");
    act(&mut f, Action::RedoLayout);
    assert_eq!(columns(&mut f), "b* a c");
    act(&mut f, Action::RedoLayout);
    assert_eq!(columns(&mut f), "b a c*");
}

#[test]
fn undo_focus_ignore_only_steps_through_rearrangements() {
    let (mut f, id) = fixture_with(r#"undo-focus "ignore";"#);
    wander(&mut f, id);
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "c* b a");
}

#[test]
fn a_click_in_the_overview_keeps_the_pointer_on_that_spot() {
    let (mut f, id) = fixture();
    for name in ["a", "b"] {
        let surface = open(&mut f, id, name);
        let window = f.client(id).window(&surface);
        window.set_size(600, 400);
        window.commit();
        f.double_roundtrip(id);
    }
    refresh(&mut f);
    act(&mut f, Action::ToggleOverview);

    // Find a spot on the shrunken "a" and where in the window it is.
    let output = f.niri_output(1);
    let origin = f.niri().global_space.output_geometry(&output).unwrap().loc;
    let a = id_of(&mut f, "a");
    let (pos, offset) = (0..1080)
        .step_by(10)
        .flat_map(|y| (0..1920).step_by(10).map(move |x| (x, y)))
        .find_map(|(x, y)| {
            let pos = Point::from((f64::from(x), f64::from(y)));
            let (mapped, offset) = f.niri().layout.window_offset_under(&output, pos)?;
            (mapped.id().get() == a).then_some((pos, offset))
        })
        .expect("\"a\" is visible in the overview");

    // What a left click there does: remember the spot, then pick the window and close.
    f.niri_state().move_cursor(origin.to_f64() + pos);
    f.niri_state().auto_master_click(false);
    let window = f
        .niri_state()
        .niri
        .layout
        .windows()
        .find(|(_, m)| m.id().get() == a);
    let window = window.unwrap().1.window.clone();
    f.niri_state().niri.layout.activate_window(&window);
    f.niri_state().niri.layout.close_overview();
    refresh(&mut f);

    let monitor = f.niri().layout.monitor_for_output(&output).unwrap();
    let rect = monitor.active_window_visual_rectangle().unwrap();
    let expected = origin.to_f64() + rect.loc + offset;
    let pointer = f.niri().seat.get_pointer().unwrap().current_location();
    assert_eq!(columns(&mut f), "a* b");
    assert!(
        (pointer.x - expected.x).abs() < 1.5 && (pointer.y - expected.y).abs() < 1.5,
        "pointer {pointer:?}, expected {expected:?}"
    );
}

#[test]
fn warp_ring_settings_parse() {
    let config = Config::parse_mem(
        r##"cursor { warp-ring { color "#ff00ff"; radius 40; width 5; hold-ms 90; fade-ms 10; min-distance 0; }; }"##,
    )
    .unwrap();
    let ring = config.cursor.warp_ring;
    assert!(!ring.off && ring.color.is_some());
    assert_eq!(
        (ring.radius, ring.width, ring.hold_ms, ring.fade_ms),
        (40., 5., 90, 10)
    );
    assert!(
        Config::parse_mem("cursor { warp-ring { off; }; }")
            .unwrap()
            .cursor
            .warp_ring
            .off
    );
}

#[test]
fn undo_depth_limits_how_far_back_it_goes() {
    let (mut f, id) = fixture_with("undo-depth 1;");
    wander(&mut f, id);
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "b a* c");
    act(&mut f, Action::UndoLayout);
    assert_eq!(columns(&mut f), "b a* c", "nothing further back is kept");
}

#[test]
fn edge_resist_is_off_until_written_and_takes_an_acceleration() {
    let off = Config::parse_mem("").unwrap().cursor.edge_resist;
    assert!(!off.on);

    let bare = Config::parse_mem("cursor { edge-resist; }").unwrap();
    assert!(bare.cursor.edge_resist.on);
    assert_eq!(bare.cursor.edge_resist.min_accel, 0.);

    let tuned = Config::parse_mem("cursor { edge-resist { min-accel -500; }; }").unwrap();
    assert!(tuned.cursor.edge_resist.on);
    assert_eq!(tuned.cursor.edge_resist.min_accel, -500.);

    let disabled = Config::parse_mem("cursor { edge-resist { off; }; }").unwrap();
    assert!(!disabled.cursor.edge_resist.on);
}

//! The wasm half of `floating-panel-demo`: one floating panel built from
//! nodes instead of page sections.
//!
//! A wasm panel draws a node tree, and the node vocabulary has no track, so
//! the two values a slider would hold are stepped by buttons here and the
//! bar beside them is text. A panel also reports only `dismissed` to a wasm
//! plugin, so where it was dragged to is not remembered the way the
//! TypeScript demo remembers it.

use std::cell::RefCell;

use exports::sunbird::plugin::ui_handler::Event;
use sunbird::plugin::{
   settings::{
      Kind,
      Spec,
      SwitchSpec,
      Value,
      define,
      get,
   },
   types::Icon,
   ui::{
      Align,
      Button,
      ButtonStyle,
      Component,
      FloatingPanel,
      Input,
      InputStyle,
      Mounted,
      Node,
      PanelHeight,
      PanelWidth,
      Scroll,
      Space,
      Stack,
      Text,
      TextStyle,
      Toggle,
      mount,
      open_floating_panel,
      set_floating_panel,
   },
};
use sunbird_sdk::Slot;

/// Every node a press can land on. The derive numbers them from zero, and
/// nodes that take no press carry [`PLAIN`] instead.
#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   /// The composer button that opens and closes the panel.
   Open,
   /// The panel's root, which hears `dismissed` when its cross is pressed.
   Panel,
   VolumeDown,
   VolumeUp,
   ZoomDown,
   ZoomUp,
   LowDown,
   LowUp,
   HighDown,
   HighUp,
   Apply,
   Reset,
   AddRow,
   Highlight,
   Note,
}

/// A tag no handler converts, for the nodes that only show something.
const PLAIN: u32 = 1000;

/// The settings page, which a `#[derive(Settings)]` struct cannot describe
/// because it has a button on it.
fn define_settings() {
   define(&[
      Spec {
         key:         "open".to_owned(),
         title:       "Floating panel".to_owned(),
         description: Some("Opens or closes the demo panel.".to_owned()),
         kind:        Kind::Button(None),
      },
      Spec {
         key:         "dragAnywhere".to_owned(),
         title:       "Drag from anywhere".to_owned(),
         description: Some("Move it by any part of it, not only its title bar.".to_owned()),
         kind:        Kind::Switch(SwitchSpec {
            default: false,
            holds:   None,
         }),
      },
      Spec {
         key:         "minimizable".to_owned(),
         title:       "Collapse control".to_owned(),
         description: Some("Draw the dash in its header that collapses it.".to_owned()),
         kind:        Kind::Switch(SwitchSpec {
            default: true,
            holds:   None,
         }),
      },
      Spec {
         key:         "closable".to_owned(),
         title:       "Close control".to_owned(),
         description: Some("Draw the cross in its header.".to_owned()),
         kind:        Kind::Switch(SwitchSpec {
            default: true,
            holds:   None,
         }),
      },
      Spec {
         key:         "fitWidth".to_owned(),
         title:       "Fit to content".to_owned(),
         description: Some(
            "Widen it to its widest row instead of keeping the host's width.".to_owned(),
         ),
         kind:        Kind::Switch(SwitchSpec {
            default: false,
            holds:   None,
         }),
      },
      Spec {
         key:         "fitHeight".to_owned(),
         title:       "Never scroll".to_owned(),
         description: Some("Drop the body's height cap, so it grows with every row.".to_owned()),
         kind:        Kind::Switch(SwitchSpec {
            default: false,
            holds:   None,
         }),
      },
   ]);
}

/// A switch's value, or `default` before it has ever been touched.
fn switch(key: &str, default: bool) -> bool {
   match get(key) {
      Value::Switch(on) => on,
      _ => default,
   }
}

fn look() -> FloatingPanel {
   FloatingPanel {
      title:         "Floating panel demo (wasm)".to_owned(),
      at:            None,
      minimized:     false,
      drag_anywhere: switch("dragAnywhere", false),
      minimizable:   switch("minimizable", true),
      closable:      switch("closable", true),
      max_height:    if switch("fitHeight", false) {
         PanelHeight::Fit
      } else {
         PanelHeight::Fixed(420.0)
      },
      width:         if switch("fitWidth", false) {
         PanelWidth::Fit
      } else {
         PanelWidth::Standard
      },
      // Fitted, it may grow to its widest row but never past this, and it
      // keeps a readable width when its rows are short.
      min_width:     Some(260.0),
      max_width:     Some(720.0),
   }
}

/// Applies the settings to the open panel. `set_floating_panel` changes it
/// where it stands, so nothing has to be closed and rebuilt.
fn apply_look() {
   PANEL.with_borrow(|panel| {
      if let Some(panel) = panel {
         let _ = set_floating_panel(&panel.mounted, &look());
      }
   });
}

fn toggle_panel() {
   if PANEL.with_borrow(Option::is_some) {
      PANEL.set(None);
   } else if let Err(err) = open() {
      sunbird::plugin::ui::toast(&format!("floating panel: {err}"));
   }
}

const VOLUME_STEP: i32 = 5;
const ZOOM_STEP: i32 = 25;
const WINDOW_STEP: i32 = 5;
const BAR: usize = 16;

struct State {
   volume:    i32,
   zoom:      i32,
   low:       i32,
   high:      i32,
   rows:      u32,
   highlight: bool,
   applied:   String,
   note:      String,
}

impl Default for State {
   fn default() -> Self {
      Self {
         volume:    40,
         zoom:      100,
         low:       20,
         high:      70,
         rows:      1,
         highlight: true,
         applied:   "nothing yet".to_owned(),
         note:      String::new(),
      }
   }
}

/// The panel while it is open. Dropping `mounted` closes it, and the nodes
/// are kept so a press can update them in place instead of rebuilding.
struct Panel {
   mounted:   Mounted,
   highlight: Node,
   volume:   Node,
   zoom:     Node,
   window:   Node,
   applied:  Node,
   rows:     Node,
}

thread_local! {
   static OPENER: RefCell<Option<(Node, Mounted)>> = const { RefCell::new(None) };
   static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
   static STATE: RefCell<State> = RefCell::new(State::default());
}

fn stack(gap: Space, align: Align) -> Stack {
   Stack {
      gap,
      align,
      // A row that outgrows the card wraps instead of running off its right
      // edge, where nothing on it could be pressed.
      wrap: true,
   }
}

fn ui(err: sunbird::plugin::ui::UiError) -> String {
   err.name().to_owned()
}

fn text_node(tag: u32, value: &str, style: TextStyle) -> Result<Node, String> {
   Node::create(tag, &Component::Text(Text {
      value: value.to_owned(),
      style,
      color: None,
   }))
   .map_err(ui)
}

fn button_node(tag: Hook, label: &str, style: ButtonStyle) -> Result<Node, String> {
   Node::create(tag.into(), &Component::Button(Button {
      label:    label.to_owned(),
      icon:     None,
      style,
      active:   false,
      disabled: false,
   }))
   .map_err(ui)
}

/// A label, the value as a bar of blocks, and a pair of step buttons: what a
/// `slider` section draws in one row for a TypeScript plugin.
fn track(
   title: &str,
   value: &str,
   level: f32,
   down: (Hook, &str),
   up: (Hook, &str),
) -> Result<(Node, Node), String> {
   let column = Node::create(PLAIN, &Component::Column(stack(Space::Xs, Align::Stretch)))
      .map_err(ui)?;
   column.insert(&text_node(PLAIN, title, TextStyle::Label)?, None);
   let row = Node::create(PLAIN, &Component::Row(stack(Space::Sm, Align::Center))).map_err(ui)?;
   let readout = text_node(PLAIN, &format!("{} {value}", bar(level)), TextStyle::Code)?;
   row.insert(&readout, None);
   row.insert(&button_node(down.0, down.1, ButtonStyle::Secondary)?, None);
   row.insert(&button_node(up.0, up.1, ButtonStyle::Secondary)?, None);
   column.insert(&row, None);
   Ok((column, readout))
}

fn bar(level: f32) -> String {
   let filled = (level.clamp(0.0, 1.0) * BAR as f32).round() as usize;
   format!(
      "{}{}",
      "\u{2588}".repeat(filled),
      "\u{2591}".repeat(BAR - filled)
   )
}

fn fraction(value: i32, min: i32, max: i32) -> f32 {
   (value - min) as f32 / (max - min) as f32
}

fn volume_text(state: &State) -> String {
   format!(
      "{} {}%",
      bar(fraction(state.volume, 0, 100)),
      state.volume
   )
}

fn zoom_text(state: &State) -> String {
   format!(
      "{} {}%",
      bar(fraction(state.zoom, 50, 200)),
      state.zoom
   )
}

fn window_text(state: &State) -> String {
   format!("{}\u{2013}{}", state.low, state.high)
}

fn set_text(node: &Node, value: &str, style: TextStyle) {
   let _ = node.update(&Component::Text(Text {
      value: value.to_owned(),
      style,
      color: None,
   }));
}

/// Builds the tree and hands it to the host as a floating panel.
fn open() -> Result<(), String> {
   let state = snapshot();
   let root = Node::create(
      Hook::Panel.into(),
      &Component::Column(stack(Space::Md, Align::Stretch)),
   )
   .map_err(ui)?;
   root.insert(
      &text_node(
         PLAIN,
         "Nodes, not sections: the steps stand in for a slider.",
         TextStyle::Muted,
      )?,
      None,
   );
   let (volume_row, volume) = track(
      "Volume",
      &format!("{}%", state.volume),
      fraction(state.volume, 0, 100),
      (Hook::VolumeDown, "-5"),
      (Hook::VolumeUp, "+5"),
   )?;
   root.insert(&volume_row, None);
   let (zoom_row, zoom) = track(
      "Zoom",
      &format!("{}%", state.zoom),
      fraction(state.zoom, 50, 200),
      (Hook::ZoomDown, "-25"),
      (Hook::ZoomUp, "+25"),
   )?;
   root.insert(&zoom_row, None);
   root.insert(&text_node(PLAIN, "Window", TextStyle::Label)?, None);
   let window = text_node(PLAIN, &window_text(&state), TextStyle::Code)?;
   let window_row =
      Node::create(PLAIN, &Component::Row(stack(Space::Sm, Align::Center))).map_err(ui)?;
   window_row.insert(&window, None);
   window_row.insert(
      &button_node(Hook::LowDown, "low -", ButtonStyle::Secondary)?,
      None,
   );
   window_row.insert(&button_node(Hook::LowUp, "low +", ButtonStyle::Secondary)?, None);
   window_row.insert(
      &button_node(Hook::HighDown, "high -", ButtonStyle::Secondary)?,
      None,
   );
   window_row.insert(
      &button_node(Hook::HighUp, "high +", ButtonStyle::Secondary)?,
      None,
   );
   root.insert(&window_row, None);
   let buttons =
      Node::create(PLAIN, &Component::Row(stack(Space::Sm, Align::Center))).map_err(ui)?;
   buttons.insert(&button_node(Hook::Apply, "Apply", ButtonStyle::Primary)?, None);
   buttons.insert(
      &button_node(Hook::AddRow, "Add a row", ButtonStyle::Secondary)?,
      None,
   );
   buttons.insert(&button_node(Hook::Reset, "Reset", ButtonStyle::Danger)?, None);
   root.insert(&buttons, None);
   let highlight = Node::create(Hook::Highlight.into(), &highlight_switch(state.highlight))
      .map_err(ui)?;
   root.insert(&highlight, None);
   let applied = text_node(PLAIN, &format!("Applied: {}", state.applied), TextStyle::Body)?;
   root.insert(&applied, None);
   root.insert(&Node::create(PLAIN, &Component::Divider).map_err(ui)?, None);
   // A text box, which reports what was typed and what was entered.
   root.insert(
      &Node::create(Hook::Note.into(), &Component::Input(Input {
         initial:     state.note.clone(),
         placeholder: "A note, which this panel echoes".to_owned(),
         style:       InputStyle::Plain,
         multiline:   false,
      }))
      .map_err(ui)?,
      None,
   );
   // The five text styles, then the button styles the desktop host draws:
   // ghost and pill reach Mana's secondary button, so they are not here.
   let styles = Node::create(PLAIN, &Component::Row(stack(Space::Sm, Align::Center))).map_err(ui)?;
   for (value, style) in [
      ("heading", TextStyle::Heading),
      ("label", TextStyle::Label),
      ("body", TextStyle::Body),
      ("muted", TextStyle::Muted),
      ("code", TextStyle::Code),
   ] {
      styles.insert(&text_node(PLAIN, value, style)?, None);
   }
   root.insert(&styles, None);
   let variants =
      Node::create(PLAIN, &Component::Row(stack(Space::Sm, Align::Center))).map_err(ui)?;
   for (label, style) in [
      ("primary", ButtonStyle::Primary),
      ("secondary", ButtonStyle::Secondary),
      ("danger", ButtonStyle::Danger),
   ] {
      variants.insert(&button_node(Hook::Apply, label, style)?, None);
   }
   variants.insert(
      &Node::create(Hook::Apply.into(), &Component::Button(Button {
         label:    "icon".to_owned(),
         icon:     Some(Icon::Mana("PuzzlePiecePlus".to_owned())),
         style:    ButtonStyle::Icon,
         active:   false,
         disabled: false,
      }))
      .map_err(ui)?,
      None,
   );
   // A button with a label beside its icon, and a bare icon node after it.
   variants.insert(
      &Node::create(Hook::Apply.into(), &Component::Button(Button {
         label:    "labelled".to_owned(),
         icon:     Some(Icon::Mana("MagnifyingGlassPlus".to_owned())),
         style:    ButtonStyle::Secondary,
         active:   false,
         disabled: false,
      }))
      .map_err(ui)?,
      None,
   );
   // Not a button: the icon node on its own, which is why it does nothing
   // when pressed.
   variants.insert(
      &Node::create(PLAIN, &Component::Icon(Icon::Mana("SettingsCircle".to_owned())))
         .map_err(ui)?,
      None,
   );
   root.insert(&variants, None);
   root.insert(&Node::create(PLAIN, &Component::Divider).map_err(ui)?, None);
   // A scroll of its own, so the rows scroll inside the panel's own cap.
   let rows = Node::create(PLAIN, &Component::Scroll(Scroll {
      max_height: Some(120),
      columns:    1,
   }))
   .map_err(ui)?;
   root.insert(&rows, None);
   let mounted = open_floating_panel(
      &FloatingPanel {
         at: Some((900.0, 120.0)),
         ..look()
      },
      &root,
   )
   .map_err(ui)?;
   PANEL.set(Some(Panel {
      mounted,
      highlight,
      volume,
      zoom,
      window,
      applied,
      rows,
   }));
   refill_rows();
   Ok(())
}

/// Keeps the rows under the body at the counted number, which is how the body
/// is pushed past `max_height` and made to scroll.
fn refill_rows() {
   let count = STATE.with_borrow(|state| state.rows);
   PANEL.with_borrow(|panel| {
      let Some(panel) = panel else {
         return;
      };
      for row in 1..=count {
         if let Ok(node) = text_node(PLAIN, &format!("Row {row} of {count}"), TextStyle::Muted) {
            panel.rows.insert(&node, None);
         }
      }
   });
}

fn highlight_switch(on: bool) -> Component {
   Component::Toggle(Toggle {
      label: "Highlight the state".to_owned(),
      on,
   })
}

fn snapshot() -> State {
   STATE.with_borrow(|state| State {
      applied: state.applied.clone(),
      note: state.note.clone(),
      ..*state
   })
}

fn redraw() {
   let state = snapshot();
   PANEL.with_borrow(|panel| {
      let Some(panel) = panel else {
         return;
      };
      set_text(&panel.volume, &volume_text(&state), TextStyle::Code);
      set_text(&panel.zoom, &zoom_text(&state), TextStyle::Code);
      set_text(&panel.window, &window_text(&state), TextStyle::Code);
      let note = if state.note.is_empty() {
         String::new()
      } else {
         format!("
Note: {}", state.note)
      };
      set_text(
         &panel.applied,
         &format!("Applied: {}{note}", state.applied),
         if state.highlight { TextStyle::Heading } else { TextStyle::Body },
      );
      // The host draws a toggle from its node, so the node is what has to
      // carry the new value: without this it keeps the one it was created
      // with however often it is pressed.
      let _ = panel.highlight.update(&highlight_switch(state.highlight));
   });
}

fn step(hook: Hook) {
   STATE.with_borrow_mut(|state| match hook {
      Hook::VolumeDown => state.volume = (state.volume - VOLUME_STEP).max(0),
      Hook::VolumeUp => state.volume = (state.volume + VOLUME_STEP).min(100),
      Hook::ZoomDown => state.zoom = (state.zoom - ZOOM_STEP).max(50),
      Hook::ZoomUp => state.zoom = (state.zoom + ZOOM_STEP).min(200),
      // The ends hold each other apart, as a `range` section's thumbs do.
      Hook::LowDown => state.low = (state.low - WINDOW_STEP).max(0),
      Hook::LowUp => state.low = (state.low + WINDOW_STEP).min(state.high),
      Hook::HighDown => state.high = (state.high - WINDOW_STEP).max(state.low),
      Hook::HighUp => state.high = (state.high + WINDOW_STEP).min(100),
      _ => {},
   });
   redraw();
}

struct FloatingPanelDemo;

#[sunbird_sdk::plugin(
   tags: Hook,
   platform: "desktop",
   description: "Example wasm floating panel: node tree, stepped values and a scrolling body",
   version: "0.1.0",
   author: "sunbird",
   enabled: false,
   unlisted: true,
)]
impl Plugin for FloatingPanelDemo {
   async fn init() -> Result<(), String> {
      let node = Node::create(Hook::Open.into(), &Component::Button(Button {
         label:    "Floating panel demo".to_owned(),
         icon:     Some(Icon::Mana("PuzzlePiecePlus".to_owned())),
         style:    ButtonStyle::Icon,
         active:   false,
         disabled: false,
      }))
      .map_err(ui)?;
      let mounted = mount(Slot::ComposerActions.name(), &node).map_err(ui)?;
      OPENER.set(Some((node, mounted)));
      define_settings();
      Ok(())
   }

   async fn setting_pressed(key: String) {
      if key == "open" {
         toggle_panel();
      }
   }

   async fn setting_changed(_key: String, _value: Value) {
      apply_look();
   }

   async fn ui_event(tag: Hook, event: Event, _place: sunbird::plugin::types::Place) {
      match (tag, event) {
         (Hook::Open, Event::Press) => toggle_panel(),
         // The host reports this when the panel's own cross closed it.
         (Hook::Panel, Event::Dismissed) => PANEL.set(None),
         (Hook::Apply, Event::Press) => {
            STATE.with_borrow_mut(|state| {
               state.applied = format!(
                  "volume {}, zoom {}, window {}-{}",
                  state.volume, state.zoom, state.low, state.high
               );
            });
            redraw();
         },
         (Hook::AddRow, Event::Press) => {
            STATE.with_borrow_mut(|state| state.rows += 1);
            refill_rows();
         },
         (Hook::Reset, Event::Press) => {
            STATE.set(State::default());
            // The rows already on screen stay, so the panel is rebuilt.
            if PANEL.with_borrow(Option::is_some) {
               PANEL.set(None);
               let _ = open();
            }
         },
         (Hook::Highlight, Event::Toggled(on)) => {
            STATE.with_borrow_mut(|state| state.highlight = on);
            redraw();
         },
         // `input` is each keystroke, `submit` the Enter that ended it.
         (Hook::Note, Event::Input(text) | Event::Submit(text)) => {
            STATE.with_borrow_mut(|state| state.note = text);
            redraw();
         },
         (hook, Event::Press) => step(hook),
         _ => {},
      }
   }
}

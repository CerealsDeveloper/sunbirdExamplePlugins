// @description Example floating panel: sliders, a two-thumb range, buttons and a scrolling body
// @version 0.1.0
// @author sunbird
// @platform desktop
// @unlisted
"use strict";
(() => {
  // plugins/floating-panel-demo/src/index.ts
  var state = {
    volume: 40,
    zoom: 100,
    low: 20,
    high: 70,
    accent: "blurple",
    rows: ["left"],
    applied: "nothing yet",
    live: true,
    note: ""
  };
  var panel = null;
  var page = null;
  var sections = () => {
    const out = [
      {
        type: "text",
        title: "Sections",
        text: "Drag a thumb, press a button, add rows until the body scrolls."
      },
      {
        type: "notice",
        title: "Every section kind",
        text: "notice, text, code, buttons, switch, field, slider and range."
      },
      // A slider reports while it moves and once more on release. The value it
      // draws is the one under the pointer until the drag ends, so a redraw
      // from `onSlide` never fights the hand holding it.
      {
        type: "slider",
        title: "Volume",
        readout: `${state.volume}%`,
        value: state.volume,
        min: 0,
        max: 100,
        step: 1,
        onSlide: (value) => {
          state.volume = Math.round(value);
          redraw();
        }
      },
      {
        type: "slider",
        title: "Zoom",
        readout: `${state.zoom}%`,
        value: state.zoom,
        min: 50,
        max: 200,
        step: 25,
        onSlide: (value) => {
          state.zoom = Math.round(value);
          redraw();
        }
      },
      // Two thumbs on one track. The low end never passes the high one.
      {
        type: "range",
        title: "Window",
        readout: `${state.low}\u2013${state.high}`,
        low: state.low,
        high: state.high,
        min: 0,
        max: 100,
        step: 5,
        onSlide: (low, high) => {
          state.low = Math.round(low);
          state.high = Math.round(high);
          redraw();
        }
      },
      // Discord's own dropdown, the component a Sunbird setting of
      // `type: "select"` already drew, now reachable from a section. An option
      // is a value with a label of its own, or a bare string that is both.
      {
        type: "select",
        title: "Accent",
        description: "Picks by value, and shows the label of the one picked.",
        value: state.accent,
        options: [
          { value: "blurple", label: "Blurple" },
          { value: "green", label: "Green" },
          "custom"
        ],
        onChange: (value) => {
          state.accent = value;
          redraw();
        }
      },
      {
        type: "buttons",
        title: "Buttons",
        buttons: [
          { label: "Apply", primary: true, onPress: apply },
          { label: "Reset", danger: true, onPress: reset },
          { label: "As a page", onPress: openAsPage }
        ]
      },
      // An icon with no label is the whole button; with one it draws ahead of
      // the text. A name Mana does not know falls back to a puzzle piece
      // instead of failing, so a row of identical icons means a wrong name.
      {
        type: "buttons",
        title: "Icon buttons",
        buttons: [
          {
            label: "",
            icon: "res://ic_mana_magnifying_glass_plus",
            onPress: () => pressed("icon only")
          },
          {
            label: "Labelled",
            icon: "res://ic_mana_settings_circle",
            onPress: () => pressed("labelled icon")
          },
          {
            label: "Accented",
            icon: "res://ic_mana_puzzle_piece_plus",
            primary: true,
            onPress: () => pressed("accented icon")
          }
        ]
      },
      // "spread" puts the first button against the left edge and the last
      // against the right, which is the one alignment a row does itself.
      {
        type: "buttons",
        title: `Add a row (${state.rows.length} so far)`,
        align: "spread",
        buttons: [
          { label: "Left", onPress: () => addRow("left") },
          { label: "Centre", onPress: () => addRow("center") },
          { label: "Right", onPress: () => addRow("right") }
        ]
      },
      // Each row is capped well under the panel, so there is a width left for
      // its alignment to place it in.
      ...state.rows.map((align, index) => ({
        type: "text",
        align,
        maxWidth: 120,
        text: `Row ${index + 1}: ${align}`
      })),
      // A switch and a text box, both owned by the host: the switch redraws
      // from the value the plugin keeps, the box keeps its own text.
      {
        type: "switch",
        title: "Live updates",
        description: "Only flips its own value, to show a switch following the plugin's state.",
        value: state.live,
        onToggle: (on) => {
          state.live = on;
          redraw();
        }
      },
      {
        type: "field",
        title: "Note",
        description: "Echoed into the state block as it is typed.",
        value: state.note,
        onInput: (text) => {
          state.note = text;
          redraw();
        }
      },
      // A section that would otherwise stretch the panel, held to a width of
      // its own instead: nothing is capped unless the plugin caps it.
      {
        type: "code",
        title: "State",
        text: JSON.stringify(state, null, 1),
        highlight: true,
        maxWidth: 260
      }
    ];
    return out;
  };
  function redraw() {
    if (!panel) return;
    if (!panel.update({ sections: sections(), ...chrome() })) panel = null;
    panel?.setHeader(header());
  }
  var header = () => [
    { type: "badge", text: `${state.rows.length}`, color: 5793266 },
    {
      type: "button",
      label: "+",
      onPress: () => addRow("left")
    }
  ];
  var chrome = () => ({
    drag: settings.dragAnywhere ? "panel" : "header",
    minimizable: settings.minimizable,
    closable: settings.closable,
    width: settings.fitWidth ? "fit" : 340,
    // Nothing bounds a panel's width unless the plugin bounds it: fitted, this
    // one grows to its widest row and stops there.
    minWidth: 260,
    maxWidth: 720,
    // A number of pixels, or "fit" for a body that never scrolls.
    maxHeight: settings.fitHeight ? "fit" : 420
  });
  function apply() {
    state.applied = `volume ${state.volume}, zoom ${state.zoom}, window ${state.low}-${state.high}, ${state.accent}`;
    redraw();
  }
  function pressed(what) {
    state.applied = `pressed the ${what} button`;
    redraw();
  }
  function addRow(align) {
    state.rows.push(align);
    redraw();
  }
  function reset() {
    state.volume = 40;
    state.zoom = 100;
    state.low = 20;
    state.high = 70;
    state.accent = "blurple";
    state.rows = ["left"];
    state.applied = "nothing yet";
    redraw();
  }
  function open() {
    if (panel) return;
    const at = phoenix.storage.get("at") ?? { x: 900, y: 120 };
    panel = phoenix.ui.showFloatingPanel({
      title: "Floating panel demo",
      x: at.x,
      y: at.y,
      minimized: phoenix.storage.get("minimized") ?? false,
      ...chrome(),
      sections: sections(),
      header: header(),
      onClose: () => {
        panel = null;
      },
      // Where it was dragged to and whether its own control collapsed it, so
      // the next open starts where the last one left off.
      onMove: (x, y) => phoenix.storage.set("at", { x, y }),
      onMinimize: (minimized) => phoenix.storage.set("minimized", minimized)
    });
  }
  function openAsPage() {
    page?.close();
    page = phoenix.ui.openPage({
      title: "The panel's sections, as a page",
      sections: sections()
    });
  }
  function toggle() {
    if (panel) {
      panel.close();
      panel = null;
      return;
    }
    open();
  }
  var settings = phoenix.settings.define({
    dragAnywhere: {
      type: "switch",
      title: "Drag from anywhere",
      description: "Move it by any part of it, not only its title bar.",
      default: false,
      onChange: redraw
    },
    minimizable: {
      type: "switch",
      title: "Collapse control",
      description: "Draw the dash in its header that collapses it.",
      default: true,
      onChange: redraw
    },
    closable: {
      type: "switch",
      title: "Close control",
      description: "Draw the cross in its header. Without it, only this page closes the panel.",
      default: true,
      onChange: redraw
    },
    fitWidth: {
      type: "switch",
      title: "Fit to content",
      description: "Widen it to its widest row instead of keeping the host's width.",
      default: false,
      onChange: redraw
    },
    fitHeight: {
      type: "switch",
      title: "Never scroll",
      description: "Drop the body's height cap, so it grows with every row added.",
      default: false,
      onChange: redraw
    },
    open: {
      type: "button",
      title: "Floating panel",
      description: "Opens or closes the demo panel.",
      onPress: toggle
    },
    asPage: {
      type: "button",
      title: "Same sections as a page",
      description: "Draws the panel's own sections, sliders and all, through `openPage`.",
      onPress: openAsPage
    }
  });
  var button = phoenix.ui.addComposerButton({
    icon: "res://ic_mana_puzzle_piece_plus",
    label: "Floating panel demo",
    onPress: toggle
  });
  phoenix.onUnload(() => {
    button();
    panel?.close();
    panel = null;
    page?.close();
    page = null;
  });
})();

"""Native offline preset editor. No Lightroom host or web view required."""
import json
from gettext import gettext as _
from pathlib import Path
from gi.repository import Adw, Gdk, Gtk
from core import preset


def label_for(widget, text):
    widget.update_property([Gtk.AccessibleProperty.LABEL], [text])


class Editor:
    def __init__(self, studio):
        self.studio = studio
        self.rows = {}
        self.held = None
        self.reverse = False
        self.page = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=20,
                      margin_start=16, margin_end=16, margin_top=12, margin_bottom=24)
        self.page.set_child(Adw.Clamp(child=box, maximum_size=680, tightening_threshold=520))
        top = Gtk.Box(spacing=8)
        heading = Gtk.Label(label=_("Develop Preset"), xalign=0, hexpand=True,
                            css_classes=["title-2"], wrap=True)
        top.append(heading)
        self.small = Adw.Breakpoint.new(Adw.BreakpointCondition.parse("max-width: 480sp"))
        self.small.add_setter(heading, "label", _("Preset"))
        studio.window.add_breakpoint(self.small)
        self.reset = Gtk.Button(label=_("_Reset"), use_underline=True, valign=Gtk.Align.CENTER)
        self.reset.connect("clicked", self.confirm_reset)
        top.append(self.reset)
        self.export = Gtk.Button(label=_("_Export XMP…"), use_underline=True,
                                 valign=Gtk.Align.CENTER, css_classes=["suggested-action"])
        self.export.connect("clicked", self.write)
        top.append(self.export)
        box.append(top)
        group = Adw.PreferencesGroup()
        self.name = Adw.EntryRow(title=_("Preset Name"), text=_("Studio edit"))
        group.add(self.name)
        box.append(group)
        for spec in json.loads(Path(__file__).with_name("controls.json").read_text()):
            if spec["id"] in ("Exposure", "Texture"):
                group = Adw.PreferencesGroup(title=_("Tone") if not self.rows else _("Presence and Color"))
                box.append(group)
            group.add(self.control(spec))
        box.append(Gtk.Label(label=_("Only checked adjustments are exported. Hold a key and scroll to adjust. Hold Shift for larger steps."),
                             wrap=True, xalign=0, css_classes=["dim-label"]))
        keys = Gtk.EventControllerKey()
        keys.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        keys.connect("key-pressed", self.press)
        keys.connect("key-released", self.release)
        studio.window.add_controller(keys)
        scroll = Gtk.EventControllerScroll.new(Gtk.EventControllerScrollFlags.VERTICAL |
                                               Gtk.EventControllerScrollFlags.DISCRETE)
        scroll.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        scroll.connect("scroll", self.scroll)
        self.page.add_controller(scroll)
        studio.window.connect("notify::is-active", self.drop)
        studio.window.connect("notify::visible-dialog", self.drop)
        studio.window.connect("notify::focus-widget", self.drop)
        self.page.connect("unmap", self.drop)
        self.update()

    def control(self, spec):
        name, key = spec["label"], spec["key"]
        exposure = spec["id"] == "Exposure"
        limit, step = (5, .01) if exposure else (100, 1)
        row = Adw.PreferencesRow(activatable=False, selectable=False)
        line = Gtk.Box(spacing=8, margin_start=12, margin_end=12, margin_top=6, margin_bottom=6,
                       height_request=42)
        row.set_child(line)
        title = Gtk.Label(label=name, xalign=0, width_chars=10)
        label_for(row, name)
        include = Gtk.CheckButton(valign=Gtk.Align.CENTER, tooltip_text=_("Include %s") % name)
        label_for(include, _("Include %s") % name)
        hint = Gtk.ShortcutLabel(accelerator=key, valign=Gtk.Align.CENTER, tooltip_text=_("Hold %s and scroll") % key)
        line.append(hint)
        line.append(include)
        line.append(title)
        adjust = Gtk.Adjustment(lower=-limit, upper=limit, step_increment=step,
                                page_increment=spec["coarse"])
        slider = Gtk.Scale(orientation=Gtk.Orientation.HORIZONTAL, hexpand=True, adjustment=adjust,
                           width_request=62, digits=2 if exposure else 0, draw_value=False)
        slider.set_round_digits(2 if exposure else 0)
        slider.set_has_origin(False)
        slider.add_mark(0, Gtk.PositionType.BOTTOM, None)
        label_for(slider, name)
        line.append(slider)
        output = Gtk.Label(width_chars=5, xalign=1, css_classes=["numeric"])
        line.append(output)
        self.rows[key] = (spec, adjust, include, row)
        def changed(*_args):
            value = adjust.get_value()
            output.set_text(f"{value:.2f}" if exposure else f"{value:.0f}")
            include.set_active(True)
        changed()
        include.set_active(False)
        adjust.connect("value-changed", changed)
        include.connect("toggled", lambda *_: self.update())
        return row

    def update(self):
        active = any(check.get_active() for _, _, check, _ in self.rows.values())
        self.export.set_sensitive(active)
        self.reset.set_sensitive(active or any(a.get_value() for _, a, _, _ in self.rows.values()))

    def drop(self, *_args):
        if self.held:
            self.rows[self.held][3].remove_css_class("accent")
            self.held = None

    def press(self, controller, keyval, code, state):
        if not self.page.get_mapped() or self.studio.window.get_visible_dialog():
            return False
        focus = self.studio.window.get_focus()
        if keyval == Gdk.KEY_Escape:
            self.drop()
            return False
        if (focus and (focus == self.name or focus.is_ancestor(self.name))) or state & (
                Gdk.ModifierType.ALT_MASK | Gdk.ModifierType.CONTROL_MASK | Gdk.ModifierType.SUPER_MASK):
            return False
        key = chr(Gdk.keyval_to_unicode(keyval)).upper()
        if key not in self.rows:
            return False
        self.drop()
        self.held = key
        self.keycode = code
        self.rows[key][3].add_css_class("accent")
        return True

    def release(self, controller, keyval, code, state):
        if self.held and self.keycode == code:
            self.drop()

    def scroll(self, controller, dx, dy):
        if not self.held or not dy:
            return False
        spec, adjust, check, _row = self.rows[self.held]
        coarse = controller.get_current_event_state() & Gdk.ModifierType.SHIFT_MASK
        delta = spec["coarse" if coarse else "normal"] * (1 if dy < 0 else -1)
        adjust.set_value(round(adjust.get_value() + (-delta if self.reverse else delta), 2))
        check.set_active(True)
        return True

    def confirm_reset(self, *_args):
        dialog = Adw.AlertDialog(heading=_("Reset Adjustments?"), body=_("This clears every value in the current preset."))
        dialog.add_response("cancel", _("Cancel"))
        dialog.add_response("reset", _("Reset"))
        dialog.set_close_response("cancel")
        dialog.set_response_appearance("reset", Adw.ResponseAppearance.DESTRUCTIVE)
        def reset(dialog, response):
            if response == "reset":
                for _, adjust, check, _row in self.rows.values():
                    adjust.set_value(0)
                    check.set_active(False)
                self.update()
        dialog.connect("response", reset)
        dialog.present(self.studio.window)

    def write(self, *_args):
        try:
            values = {spec["id"]: adj.get_value() for spec, adj, check, _ in self.rows.values()
                      if check.get_active()}
            data = preset(self.name.get_text(), values)
        except ValueError as error:
            self.studio.notify_user(str(error))
            return
        def export(path):
            if path.suffix.lower() != ".xmp":
                path = Path(str(path) + ".xmp")
            with path.open("xb") as file:
                file.write(data)
            self.studio.notify_user(_("Preset saved"))
        self.studio.choose(_("Export Preset"), "Huefletch.xmp", export)

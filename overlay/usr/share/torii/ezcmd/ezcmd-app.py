#!/usr/bin/env python3
"""EZCMD: Torii's "I forgot the command" app.

Browse commands by topic, search, copy, run the safe example right here, rank up.
"Make it yours" teaches ricing: edit the Hyprland config, swap the wallpaper, back up/restore.
Shares data + progress with the terminal version (ezcmd --cli).
GTK4 + libadwaita; only uses APIs available in Debian 13 (GTK 4.18, libadwaita 1.7).
"""
import os
import random
import shutil
import subprocess
import sys
import time
from pathlib import Path

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk  # noqa: E402

SHARE = Path(os.environ.get("TORII_SHARE", "/usr/share/torii"))
DATA = SHARE / "ezcmd" / "commands.dat"
PRAISE = SHARE / "ezcmd" / "praise.txt"
STATE = Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local/share")) / "torii"
TRIED = STATE / "ezcmd-tried"
HYPR = Path.home() / ".config" / "hypr"
LEVELS = {"1": "starter", "2": "builder", "3": "power move"}
ICONS = {  # symbolic icons that ship with GTK/Adwaita
    "Look around": "find-location-symbolic", "Files": "folder-symbolic",
    "Search": "system-search-symbolic", "Power moves": "starred-symbolic",
    "Network": "network-wireless-symbolic", "Software": "system-software-install-symbolic",
    "Torii": "emblem-system-symbolic", "System": "computer-symbolic",
    "Your computer": "computer-symbolic", "Gaming": "input-gaming-symbolic",
}
RICE = "Make it yours"

CSS = b"""
/* Torii accent: the slate blue of the torii photo (sea + sky) */
@define-color accent_bg_color #5e81ac;
@define-color accent_color #4c6f99;
@define-color accent_fg_color #ffffff;
window { font-size: 11pt; }
.cmd { font-family: monospace; font-size: 1.2em; font-weight: bold; }
.levelpill { font-size: 0.8em; padding: 1px 8px; border-radius: 99px;
        background: alpha(@accent_bg_color, 0.15); color: @accent_color; }
.tried { color: @success_color; font-weight: bold; font-size: 0.85em; }
.picture { font-style: italic; opacity: 0.85; }
.output { font-family: monospace; font-size: 0.9em; padding: 10px;
          background: alpha(@view_fg_color, 0.06); border-radius: 8px; }
.cmdcard { padding: 16px 18px; }
.rank { font-weight: bold; }
.hero { font-size: 1.3em; font-weight: bold; }
"""


def rank_for(n):  # same ranks as the terminal version
    if n >= 40:
        return "Galactic Genius"
    if n >= 25:
        return "Certified Genius"
    if n >= 10:
        return "Mad Scientist"
    if n >= 3:
        return "Lab Assistant"
    return "Fresh Intern"


def load_entries():
    out = []
    for line in DATA.read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        f = line.split("@@")
        if len(f) >= 6:
            out.append(dict(level=f[0], cat=f[1], cmd=f[2], what=f[3], pic=f[4], tryit=f[5]))
    return out


def tried_set():
    try:
        return {l for l in TRIED.read_text().splitlines() if l.strip()}
    except FileNotFoundError:
        return set()


def praise():
    try:
        return random.choice([l for l in PRAISE.read_text().splitlines() if l.strip()])
    except (FileNotFoundError, IndexError):
        return "Genius move."


def spawn(argv):
    """Start a program detached from the app (terminal, editor...)."""
    try:
        subprocess.Popen(argv, start_new_session=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except FileNotFoundError:
        pass


class Ezcmd(Adw.Application):
    def __init__(self):
        super().__init__(application_id="org.torii.Ezcmd", flags=Gio.ApplicationFlags.DEFAULT_FLAGS)
        self.entries = load_entries()
        self.cats = list(dict.fromkeys(e["cat"] for e in self.entries))
        self.connect("activate", self.on_activate)

    # ---------- window ----------
    def on_activate(self, app):
        if self.props.active_window:
            self.props.active_window.present()
            return
        prov = Gtk.CssProvider()
        prov.load_from_data(CSS)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), prov,
                                                  Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        self.win = Adw.ApplicationWindow(application=app, title="EZCMD", default_width=1000, default_height=680)
        self.toasts = Adw.ToastOverlay()
        split = Adw.NavigationSplitView(min_sidebar_width=230, max_sidebar_width=280)
        split.set_sidebar(self.build_sidebar())
        split.set_content(self.build_content())
        self.split = split
        self.toasts.set_child(split)
        self.win.set_content(self.toasts)
        # narrow window: sidebar and content become two pages
        bp = Adw.Breakpoint.new(Adw.BreakpointCondition.parse("max-width: 640sp"))
        bp.add_setter(split, "collapsed", True)
        self.win.add_breakpoint(bp)
        self.win.present()
        self.cat_list.select_row(self.cat_list.get_row_at_index(0))
        self.check_drivers()

    def build_sidebar(self):
        tv = Adw.ToolbarView()
        hb = Adw.HeaderBar()
        hb.set_title_widget(Adw.WindowTitle(title="EZCMD", subtitle="forgot a command? normal."))
        tv.add_top_bar(hb)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin_start=8, margin_end=8, margin_top=4)
        self.search = Gtk.SearchEntry(placeholder_text="Search: copy, wifi, update...")
        self.search.connect("search-changed", self.on_search)
        box.append(self.search)
        self.cat_list = Gtk.ListBox(css_classes=["navigation-sidebar"], vexpand=True)
        for name in [RICE] + self.cats:
            row = Gtk.ListBoxRow()
            row.name = name
            h = Gtk.Box(spacing=10, margin_top=6, margin_bottom=6, margin_start=6)
            h.append(Gtk.Image.new_from_icon_name("applications-graphics-symbolic" if name == RICE
                                                  else ICONS.get(name, "utilities-terminal-symbolic")))
            h.append(Gtk.Label(label=name, xalign=0))
            row.set_child(h)
            self.cat_list.append(row)
        self.cat_list.connect("row-selected", self.on_cat)
        sw = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER, vexpand=True)
        sw.set_child(self.cat_list)
        box.append(sw)
        # rank card
        rank = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, css_classes=["card"],
                       margin_bottom=10, margin_top=4)
        inner = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4, margin_start=12, margin_end=12,
                        margin_top=10, margin_bottom=10)
        self.rank_label = Gtk.Label(xalign=0, css_classes=["rank"])
        self.rank_sub = Gtk.Label(xalign=0, css_classes=["dim-label", "caption"])
        self.rank_bar = Gtk.LevelBar(min_value=0, max_value=1)
        for w in (self.rank_label, self.rank_bar, self.rank_sub):
            inner.append(w)
        rank.append(inner)
        box.append(rank)
        self.update_rank()
        tv.set_content(box)
        return Adw.NavigationPage(title="EZCMD", child=tv)

    def build_content(self):
        tv = Adw.ToolbarView()
        hb = Adw.HeaderBar()
        self.content_title = Adw.WindowTitle(title="")
        hb.set_title_widget(self.content_title)
        tv.add_top_bar(hb)
        self.banner = Adw.Banner(revealed=False)
        self.banner.connect("button-clicked", lambda *_: spawn(
            ["foot", "-e", "sh", "-c", "torii-drivers; echo; read -p 'Press Enter to close' x"]))
        tv.add_top_bar(self.banner)
        self.scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        tv.set_content(self.scroller)
        self.content_page = Adw.NavigationPage(title="Commands", child=tv)
        return self.content_page

    def show(self, title, subtitle, widgets):
        self.content_title.set_title(title)
        self.content_title.set_subtitle(subtitle)
        self.content_page.set_title(title)
        clamp = Adw.Clamp(maximum_size=760, margin_start=16, margin_end=16, margin_top=12, margin_bottom=24)
        col = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        for w in widgets:
            col.append(w)
        clamp.set_child(col)
        self.scroller.set_child(clamp)
        self.scroller.get_vadjustment().set_value(0)

    # ---------- navigation ----------
    def on_cat(self, lb, row):
        if row is None:
            return
        if self.search.get_text():
            self.search.set_text("")
        if row.name == RICE:
            self.show(RICE, "your desktop, your rules", self.rice_cards())
        else:
            items = [e for e in self.entries if e["cat"] == row.name]
            self.show(row.name, f"{len(items)} commands", [self.cmd_card(e) for e in items])
        self.split.set_show_content(True)

    def on_search(self, entry):
        q = entry.get_text().strip().lower()
        if not q:
            row = self.cat_list.get_selected_row()
            if row:
                self.on_cat(self.cat_list, row)
            return
        hits = [e for e in self.entries if q in (e["cmd"] + " " + e["what"] + " " + e["cat"]).lower()]
        if hits:
            self.show(f"“{q}”", f"{len(hits)} found", [self.cmd_card(e) for e in hits])
        else:
            sp = Adw.StatusPage(icon_name="system-search-symbolic", title="Nothing yet",
                                description="Try a simpler word, like “copy”, “folder” or “wifi”.")
            self.show(f"“{q}”", "", [sp])

    # ---------- command card ----------
    def cmd_card(self, e):
        card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, css_classes=["card", "cmdcard"])
        top = Gtk.Box(spacing=8)
        top.append(Gtk.Label(label=e["cmd"], xalign=0, selectable=True, css_classes=["cmd"], hexpand=True,
                             wrap=True))
        top.append(Gtk.Label(label=LEVELS.get(e["level"], "power move"), css_classes=["levelpill"], valign=Gtk.Align.CENTER))
        tried = Gtk.Label(label="✓ tried", css_classes=["tried"], valign=Gtk.Align.CENTER,
                          visible=e["cmd"] in tried_set())
        top.append(tried)
        card.append(top)
        card.append(Gtk.Label(label=e["what"], xalign=0, wrap=True))
        card.append(Gtk.Label(label="💡 " + e["pic"], xalign=0, wrap=True, css_classes=["picture"]))

        out = Gtk.Label(xalign=0, yalign=0, selectable=True, wrap=True, css_classes=["output"], visible=False)
        btns = Gtk.Box(spacing=8, halign=Gtk.Align.END)
        copy = Gtk.Button(label="Copy", css_classes=["flat"], tooltip_text="Copy the command, then paste it in a terminal")
        copy.connect("clicked", lambda *_: self.copy(e["cmd"]))
        btns.append(copy)
        if e["tryit"] != "-":
            run = Gtk.Button(label="Try it", css_classes=["suggested-action", "pill"],
                             tooltip_text=f"Runs a safe example:  {e['tryit']}")
            run.connect("clicked", lambda b: self.try_it(e, out, tried, b))
            btns.append(run)
        else:
            btns.append(Gtk.Label(label="best tried live in a terminal", css_classes=["dim-label", "caption"]))
        card.append(btns)
        card.append(out)
        return card

    def copy(self, text):
        self.win.get_clipboard().set(text)
        self.toast("Copied! Paste it in a terminal with Ctrl+Shift+V")

    def try_it(self, e, out, tried_label, button):
        button.set_sensitive(False)
        out.set_visible(True)
        out.set_label(f"$ {e['tryit']}\n…")

        def done(proc, res):
            button.set_sensitive(True)
            try:
                ok, stdout, _ = proc.communicate_utf8_finish(res)
            except GLib.Error as err:
                out.set_label(f"$ {e['tryit']}\n{err.message}")
                return
            text = (stdout or "").rstrip()
            if len(text) > 4000:
                text = text[:4000] + "\n…"
            out.set_label(f"$ {e['tryit']}\n{text}" if text else f"$ {e['tryit']}\n(done, no output)")
            if proc.get_successful():
                before = rank_for(len(tried_set()))
                STATE.mkdir(parents=True, exist_ok=True)
                with TRIED.open("a") as f:
                    f.write(e["cmd"] + "\n")
                after = rank_for(len(tried_set()))
                tried_label.set_visible(True)
                self.update_rank()
                self.toast(f"⭐ RANK UP: {after}!" if after != before else praise())
            else:
                self.toast("That one errored here. Errors are just feedback: try another!")

        proc = Gio.Subprocess.new(["bash", "-c", e["tryit"]],
                                  Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_MERGE)
        proc.communicate_utf8_async(None, None, done)

    def update_rank(self):
        n, total = len(tried_set()), len(self.entries)
        self.rank_label.set_label(rank_for(n))
        self.rank_sub.set_label(f"{n} of {total} commands tried")
        self.rank_bar.set_value(min(n / max(total, 1), 1))

    def toast(self, text):
        self.toasts.add_toast(Adw.Toast(title=text, timeout=3))

    # ---------- drivers banner (torii-drivers --status) ----------
    def check_drivers(self):
        if not shutil.which("torii-drivers"):
            return

        def done(proc, res):
            try:
                _, stdout, _ = proc.communicate_utf8_finish(res)
            except GLib.Error:
                return
            import json
            try:
                text = json.loads(stdout or "{}").get("text", "")
            except ValueError:
                text = ""
            if text:
                self.banner.set_title(text.lstrip("⚡ ") + ": your graphics need a driver for games.")
                self.banner.set_button_label("Set up")
                self.banner.set_revealed(True)

        proc = Gio.Subprocess.new(["torii-drivers", "--status"], Gio.SubprocessFlags.STDOUT_PIPE)
        proc.communicate_utf8_async(None, None, done)

    # ---------- "Make it yours": ricing ----------
    def rice_card(self, title, body, button=None, action=None, icon=None):
        card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, css_classes=["card", "cmdcard"])
        top = Gtk.Box(spacing=10)
        if icon:
            top.append(Gtk.Image.new_from_icon_name(icon))
        top.append(Gtk.Label(label=title, xalign=0, css_classes=["heading"], hexpand=True))
        card.append(top)
        card.append(Gtk.Label(label=body, xalign=0, wrap=True, use_markup=True))
        if button:
            b = Gtk.Button(label=button, css_classes=["suggested-action", "pill"], halign=Gtk.Align.END)
            b.connect("clicked", lambda *_: action())
            card.append(b)
        return card

    def rice_cards(self):
        hero = Gtk.Label(label="Ricing = making your desktop look and feel exactly how YOU want.",
                         xalign=0, wrap=True, css_classes=["hero"])
        sub = Gtk.Label(label="Nothing here can break Torii: back up first, experiment freely, restore if you "
                              "don't like it. Every legendary setup started as a default one.",
                        xalign=0, wrap=True, css_classes=["dim-label"])
        return [
            hero, sub,
            self.rice_card("1 · Save a backup of your look",
                           "Copies your whole desktop config to a dated folder in your home. "
                           "Do this before big experiments.",
                           "Back up now", self.backup, "document-save-symbolic"),
            self.rice_card("2 · Change the wallpaper",
                           "Pick any picture. EZCMD copies it to <tt>~/.config/hypr/</tt> and updates your config.",
                           "Choose a picture…", self.pick_wallpaper, "image-x-generic-symbolic"),
            self.rice_card("3 · Edit your desktop config",
                           "Everything about the look lives in <tt>~/.config/hypr/hyprland.lua</tt>: gaps, colors, "
                           "corners, blur, animations, keys. Change a number, save with <b>Ctrl+O</b>, and Hyprland "
                           "updates <i>instantly</i>. Try <tt>rounding = 10</tt> → <tt>20</tt> first.",
                           "Open the config", lambda: spawn(["foot", "-e", "nano", str(HYPR / "hyprland.lua")]),
                           "document-edit-symbolic"),
            self.rice_card("4 · Add a top bar",
                           "Stock Hyprland has no bar, so the screen is all yours. Want one? "
                           "<tt>sudo apt install waybar</tt>, then add <tt>hl.exec_cmd(\"waybar\")</tt> to the "
                           "start section of your config. Its look is set in <tt>~/.config/waybar/style.css</tt>.",
                           "Copy the install command", lambda: self.copy("sudo apt install waybar"),
                           "view-app-grid-symbolic"),
            self.rice_card("5 · Get ideas",
                           "The Hyprland wiki explains every setting with examples. "
                           "Search “hyprland rice” for screenshots and dotfiles to borrow from.",
                           "Open the Hyprland wiki", lambda: Gtk.UriLauncher.new("https://wiki.hypr.land").launch(
                               self.win, None, None), "help-browser-symbolic"),
            self.rice_card("6 · Undo: restore the newest backup",
                           "Didn't like where it went? Puts your last backup back.",
                           "Restore backup", self.restore, "edit-undo-symbolic"),
        ]

    def backups(self):
        return sorted(Path.home().glob("rice-backup-*"))

    def backup(self):
        dest = Path.home() / time.strftime("rice-backup-%Y-%m-%d_%H%M%S")
        shutil.copytree(HYPR, dest / "hypr", dirs_exist_ok=True)
        if (Path.home() / ".config/waybar").is_dir():
            shutil.copytree(Path.home() / ".config/waybar", dest / "waybar", dirs_exist_ok=True)
        self.toast(f"Saved to ~/{dest.name}  ·  Now go wild, genius.")

    def restore(self):
        b = self.backups()
        if not b:
            self.toast("No backup yet: use “Back up now” first.")
            return
        for part in ("hypr", "waybar"):
            if (b[-1] / part).is_dir():
                shutil.copytree(b[-1] / part, Path.home() / ".config" / part, dirs_exist_ok=True)
        self.toast(f"Restored ~/{b[-1].name}. Hyprland reloads by itself.")

    def pick_wallpaper(self):
        dlg = Gtk.FileDialog(title="Pick a wallpaper")
        filt = Gtk.FileFilter(name="Pictures")
        for m in ("image/png", "image/jpeg", "image/webp"):
            filt.add_mime_type(m)
        store = Gio.ListStore.new(Gtk.FileFilter)
        store.append(filt)
        dlg.set_filters(store)

        def done(d, res):
            try:
                f = d.open_finish(res)
            except GLib.Error:
                return  # cancelled
            src = Path(f.get_path())
            dest = HYPR / ("wallpaper" + src.suffix.lower())
            shutil.copyfile(src, dest)
            conf = HYPR / "hyprland.lua"
            text = conf.read_text()
            import re
            new, n = re.subn(r'swaybg -i [^ "]+', f"swaybg -i {dest}", text)
            if n:
                conf.write_text(new)
            if shutil.which("pkill"):
                subprocess.run(["pkill", "-x", "swaybg"])
            spawn(["swaybg", "-i", str(dest), "-m", "fill"])
            self.toast("New wallpaper! It stays after a restart too.")

        dlg.open(self.win, None, done)


if __name__ == "__main__":
    sys.exit(Ezcmd().run(None))

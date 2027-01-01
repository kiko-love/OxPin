"""Standalone GTK fixture. Test coordinates come from the toolkit layout."""
import gi
import os
import pathlib

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GLib, Gdk

window = Gtk.Window(title="Harbor • Weekly report")
window.set_default_size(640, 376)
if os.environ.get("GDK_BACKEND") == "wayland":
    window.set_decorated(False)
else:
    window.move(320, 158)
css = Gtk.CssProvider()
css.load_from_data(b"""
window {background:#f2f6fa;color:#192d44;font:15px Sans;}
#card {background:#fff;border:1px solid #d6e0ec;border-radius:12px;padding:22px;}
#title {font:bold 24px Sans;}
#hint {color:#506986;}
button {font:bold 14px Sans;background:#2265cb;color:white;border:0;
    border-radius:7px;box-shadow:none;text-shadow:none;padding:10px 24px;}
entry {padding:8px;background:white;color:#253750;border:1px solid #cad6e6;border-radius:7px;}
""")
Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(),css,800)
page = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=18,margin=26)
window.add(page)
def label(box,text,style):
    item=Gtk.Label(label=text,xalign=0)
    item.set_name(style)
    box.pack_start(item,False,False,0)
    return item
label(page,"Reports   /   Operations   /   Weekly report","hint")
card=Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=15)
card.set_name("card")
page.pack_start(card,True,True,0)
title=label(card,"Weekly shipments   /   Flight 285","title")
label(card,"January 2027     •     48 deliveries     •     CSV","hint")
entry=Gtk.Entry()
entry.set_text("North depot   /   Flight 285")
card.pack_start(entry,False,False,0)
actions=Gtk.Box(spacing=16)
card.pack_end(actions,False,False,0)
button=Gtk.Button(label="Export report")
button.set_size_request(184,48)
actions.pack_end(button,False,False,0)
label(actions,"Ready to download","hint")
window.show_all()
window.set_focus(None)
def position():
    x,y=button.translate_coordinates(window,0,0)
    _,a,b=window.get_window().get_origin()
    size=button.get_allocation()
    pathlib.Path(os.environ["RUNNER_TEMP"],"button-rect").write_text(
        f"{a+x} {b+y} {size.width} {size.height}\n")
    x,y=title.translate_coordinates(window,0,0)
    pathlib.Path(os.environ["RUNNER_TEMP"],"label-rect").write_text(
        f"{a+x} {b+y} {title.get_allocated_width()} {title.get_allocated_height()}\n")
    return False
GLib.timeout_add(500,position)
Gtk.main()

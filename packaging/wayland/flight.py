"""Fullscreen guest document with an OCR target, independent of window placement."""
import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk

window = Gtk.Window(title="Harbor • Boarding pass")
window.set_decorated(False)
sheet = Gtk.Fixed()
window.add(sheet)
label = Gtk.Label()
label.set_markup('<span font_desc="Sans Bold 28">Flight 285</span>')
sheet.put(label, 70, 640)
window.fullscreen()
window.show_all()
Gtk.main()

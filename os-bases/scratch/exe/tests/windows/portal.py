"""A stand-in for the desktop's file window, for the tests: it writes down what it was asked, and answers with the file it was told to.
portal.py FILE LOG   (on the session's bus; needs python3-dbus and python3-gi)"""
import sys
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
answer, log = sys.argv[1:3]


class Request(dbus.service.Object):
    @dbus.service.signal("org.freedesktop.portal.Request", signature="ua{sv}")
    def Response(self, how, what):
        pass


class Portal(dbus.service.Object):
    def ask(self, kind, title, o, sender):
        path = "/org/freedesktop/portal/desktop/request/%s/%s" % (sender[1:].replace(".", "_"), o["handle_token"])
        with open(log, "a") as f:
            folder = bytes(o["current_folder"]).rstrip(b"\0").decode() if "current_folder" in o else "-"
            f.write("%s|%s|%s|%s|%s\n" % (kind, title, "folder" if o.get("directory") else "file", o.get("current_name", "-"), folder))
        r = Request(bus, path)
        with open(answer) as f:
            to = f.read().strip()
        GLib.timeout_add(200, lambda: r.Response(dbus.UInt32(0 if to else 1), {"uris": dbus.Array(["file://" + x for x in to.split()], signature="s")} if to else dbus.Dictionary({}, signature="sv")) or r.remove_from_connection() or False)
        return path

    @dbus.service.method("org.freedesktop.portal.FileChooser", in_signature="ssa{sv}", out_signature="o", sender_keyword="sender")
    def OpenFile(self, parent, title, o, sender=None):
        return self.ask("open", title, o, sender)

    @dbus.service.method("org.freedesktop.portal.FileChooser", in_signature="ssa{sv}", out_signature="o", sender_keyword="sender")
    def SaveFile(self, parent, title, o, sender=None):
        return self.ask("save", title, o, sender)


name = dbus.service.BusName("org.freedesktop.portal.Desktop", bus)
Portal(bus, "/org/freedesktop/portal/desktop")
print("ready", flush=True)
GLib.MainLoop().run()

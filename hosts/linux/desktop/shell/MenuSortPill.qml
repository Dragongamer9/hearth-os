// A–Z ▾ / Most used ▾ above All apps, for every app menu style (the Mantel overhaul, desk-08). It sorts
// Launcher.qml's allApps (menu.sortBy), so every style's list, letters and rail follow it.
import QtQuick

MenuPill {
    id: sp
    property var menu: null
    label: (menu && menu.sortBy === "used" ? "Most used" : "A–Z") + " ▾"
    onPicked: {
        const p = sp.mapToItem(null, 0, sp.height);
        DeskState.popMenu.popup(menu.screen, p.x, p.y + 4, { title: "Sort" }, [
            { label: "A–Z", checked: menu.sortBy === "az", run: () => menu.sortBy = "az" },
            { label: "Most used", checked: menu.sortBy === "used", run: () => menu.sortBy = "used" }]);
    }
}

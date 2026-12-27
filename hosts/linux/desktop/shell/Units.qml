pragma Singleton
// How this PC writes measurements (Settings › Region & language: LC_MEASUREMENT, else its language). The same rule as WidgetWeather.qml's
// first choice, hosts/hearth-ui/src/units.rs and hearth-server-mode's degrees().
import QtQuick
import Quickshell

Singleton {
    readonly property bool us: {
        const lm = Quickshell.env("LC_ALL") || Quickshell.env("LC_MEASUREMENT") || Quickshell.env("LANG") || "";
        if (/^(en_US|en_LR|my_MM|es_US|chr_US|haw_US)\b/.test(lm)) return true;
        if (lm !== "") return false;
        return Qt.locale().measurementSystem === Locale.ImperialUSSystem;
    }
    function deg(c) { return Math.round(us ? c * 9 / 5 + 32 : c); }
    readonly property string degUnit: us ? "°F" : "°C"
    // "105 °F", from the °C every sensor gives
    function temp(c) { return deg(c) + " " + degUnit; }
}

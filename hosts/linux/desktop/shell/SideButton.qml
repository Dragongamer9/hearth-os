// A button of the side panel that the keys and a controller reach.
import QtQuick

RiseButton {
    activeFocusOnTab: true
    focused: activeFocus
    Keys.onReturnPressed: if (why === "") clicked()
    Keys.onEnterPressed: if (why === "") clicked()
    Keys.onSpacePressed: if (why === "") clicked()
}

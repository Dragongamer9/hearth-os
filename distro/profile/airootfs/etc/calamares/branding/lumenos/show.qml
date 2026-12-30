import QtQuick 2.0;
import calamares.slideshow 1.0;

Presentation {
    id: presentation

    Timer {
        interval: 8000
        running: presentation.activatedInCalamares
        repeat: true
        onTriggered: presentation.goToNextSlide()
    }

    Slide {
        centeredText: qsTr("Installing lumenOS.<br/>A familiar desktop, built for Linux.")
    }
    Slide {
        centeredText: qsTr("Pin apps to the taskbar from the Start menu<br/>with a right click.")
    }
    Slide {
        centeredText: qsTr("Settings lets you pick an accent colour, light or dark,<br/>and turn animations on or off.")
    }

    function onActivate() { presentation.currentSlide = 0; }
    function onLeave() { }
}

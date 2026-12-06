import QtQuick 2.0;
import calamares.slideshow 1.0;

Presentation {
    id: presentation

    function nextSlide() { presentation.goToNextSlide(); }
    Timer { interval: 8000; running: true; repeat: true; onTriggered: nextSlide() }

    Slide {
        Text {
            anchors.centerIn: parent
            horizontalAlignment: Text.AlignHCenter
            color: "#2f3437"; font.pixelSize: 26
            text: "Welcome to Torii.\nCalm on the outside. Fast underneath."
        }
    }
    Slide {
        Text {
            anchors.centerIn: parent
            horizontalAlignment: Text.AlignHCenter
            color: "#5f7f6f"; font.pixelSize: 26
            text: "Forgot a command?\nClick EZCMD on the top bar."
        }
    }
    Slide {
        Text {
            anchors.centerIn: parent
            horizontalAlignment: Text.AlignHCenter
            color: "#4f6f86"; font.pixelSize: 26
            text: "Super + Enter opens a terminal.\nThat is where the real power is."
        }
    }
}

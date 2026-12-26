import QtQuick 2.15
import calamares.slideshow 1.0

Presentation {
    id: presentation

    Timer {
        interval: 8000
        repeat: true
        running: presentation.activatedInCalamares
        onTriggered: presentation.goToNextSlide()
    }

    component Page: Slide {
        id: page
        property string title
        property string words

        Rectangle { anchors.fill: parent; color: "#FAFAFB" }
        Column {
            anchors.centerIn: parent
            spacing: 14
            Image {
                source: "welcome.png"
                width: 150; height: 150
                fillMode: Image.PreserveAspectFit
                anchors.horizontalCenter: parent.horizontalCenter
            }
            Text {
                text: page.title
                color: "#26272C"
                font { family: "Noto Sans"; pixelSize: 26; bold: true }
                anchors.horizontalCenter: parent.horizontalCenter
            }
            Text {
                text: page.words
                color: "#6B6E78"
                font { family: "Noto Sans"; pixelSize: 16 }
                width: 520
                wrapMode: Text.WordWrap
                horizontalAlignment: Text.AlignHCenter
                anchors.horizontalCenter: parent.horizontalCenter
            }
        }
    }

    Page {
        title: qsTr("Welcome to Undora OS")
        words: qsTr("The files are being copied. This takes a few minutes.")
    }
    Page {
        title: qsTr("Every change can be undone")
        words: qsTr("Undora keeps a restore point before programs are installed. Choose one when the computer starts to go back.")
    }
    Page {
        title: qsTr("All programs of Debian")
        words: qsTr("Install them from the store, or with apt.")
    }
}

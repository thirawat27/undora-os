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

    // The words of the person's language; English where there are none.
    readonly property bool thai: Qt.locale().name.startsWith("th")

    Page {
        title: presentation.thai ? "ยินดีต้อนรับสู่ Undora OS" : "Welcome to Undora OS"
        words: presentation.thai ? "กำลังคัดลอกไฟล์ ใช้เวลาไม่กี่นาที"
            : "The files are being copied. This takes a few minutes."
    }
    Page {
        title: presentation.thai ? "ย้อนกลับได้ทุกการเปลี่ยนแปลง" : "Every change can be undone"
        words: presentation.thai ? "Undora เก็บจุดย้อนกลับไว้ก่อนติดตั้งโปรแกรม เลือกได้ตอนเปิดเครื่อง"
            : "Undora keeps a restore point before programs are installed. Choose one when the computer starts to go back."
    }
    Page {
        title: presentation.thai ? "ใช้โปรแกรมของ Debian ได้ทั้งหมด" : "All programs of Debian"
        words: presentation.thai ? "ติดตั้งจากร้านแอป หรือใช้คำสั่ง apt"
            : "Install them from the store, or with apt."
    }
}

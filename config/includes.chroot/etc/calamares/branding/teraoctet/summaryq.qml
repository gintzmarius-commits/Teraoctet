import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    color: "white"
    Flickable {
        anchors { fill: parent; margins: 24; leftMargin: parent.width / 2 - 320; rightMargin: parent.width / 2 - 320 }
        contentHeight: bloc.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Rectangle {
            id: bloc
            width: parent.width
            height: lignes.height + 8
            radius: 20
            color: "#F3F5F9"
            Column {
                id: lignes
                y: 4; x: 18; width: parent.width - 36
                Repeater {
                    model: config.summaryModel
                    Item {
                        width: lignes.width
                        height: Math.max(58, texte.implicitHeight + 28)
                        Rectangle { visible: index > 0; width: parent.width; height: 1; color: "#E1E6EF" }
                        Txt { id: nom; y: 14; width: 150; text: model.title; font.weight: Font.DemiBold }
                        Txt { id: texte; x: 160; y: 14; width: parent.width - 160; text: model.message; textFormat: Text.AutoText; color: "#566178"; horizontalAlignment: Text.AlignRight; font.pixelSize: 15 }
                    }
                }
            }
        }
    }
}

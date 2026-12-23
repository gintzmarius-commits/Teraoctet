import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: page
    color: "white"
    property bool fr: Qt.locale().name.substring(0, 2) === "fr"
    function onActivate() { fr = Qt.locale().name.substring(0, 2) === "fr" }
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
                        id: ligne
                        // Au-dela de trois lignes, seulement la premiere : elle dit deja l'essentiel (quel disque est efface).
                        readonly property var morceaux: String(model.message).split(/<br *\/?>/)
                        property bool court: morceaux.length > 3
                        width: lignes.width
                        height: Math.max(58, texte.implicitHeight + 28 + (court ? 26 : 0))
                        Rectangle { visible: index > 0; width: parent.width; height: 1; color: "#E1E6EF" }
                        Txt { id: nom; y: 14; width: 150; text: model.title; font.weight: Font.DemiBold }
                        Txt { id: texte; x: 160; y: 14; width: parent.width - 160; text: ligne.court ? ligne.morceaux[0] : model.message; textFormat: Text.StyledText; color: "#566178"; horizontalAlignment: Text.AlignRight; font.pixelSize: 15 }
                        Txt {
                            visible: ligne.court
                            anchors { right: parent.right; top: texte.bottom; topMargin: 4 }
                            text: page.fr ? "Voir le détail" : "Show details"
                            color: "#0D4FCE"; font.pixelSize: 15; font.weight: Font.DemiBold
                            MouseArea { anchors.fill: parent; anchors.margins: -6; cursorShape: Qt.PointingHandCursor; onClicked: ligne.court = false }
                        }
                    }
                }
            }
        }
    }
}

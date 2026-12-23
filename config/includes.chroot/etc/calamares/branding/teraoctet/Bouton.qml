// Bouton de l'installeur : bleu plein, ou discret.
import QtQuick 2.15

Rectangle {
    id: b
    property alias text: t.text
    property bool principal: true
    signal clicked()
    implicitWidth: Math.max(108, t.implicitWidth + 48)
    implicitHeight: 42
    radius: 21
    activeFocusOnTab: true
    opacity: enabled ? 1 : 0.4
    scale: zone.pressed ? 0.95 : 1
    color: principal ? (zone.containsMouse ? "#1459DF" : "#1B66F5") : (zone.containsMouse ? "#D8E6FF" : "#E6EFFF")
    border.width: activeFocus ? 2 : 0
    border.color: "#8DB6FF"
    Behavior on scale { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
    Behavior on opacity { NumberAnimation { duration: 160 } }
    Keys.onReturnPressed: if (enabled) clicked()
    Keys.onSpacePressed: if (enabled) clicked()

    Txt { id: t; anchors.centerIn: parent; wrapMode: Text.NoWrap; font.weight: Font.DemiBold; color: b.principal ? "white" : "#0D4FCE" }
    MouseArea { id: zone; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: b.clicked() }
}

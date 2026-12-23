// Une grande case a cocher en rond.
import QtQuick 2.15

Rectangle {
    id: c
    property alias titre: t.text
    property bool pris: false
    signal choisi()
    width: 235
    height: 58
    radius: 20
    color: pris ? "#E6EFFF" : zone.containsMouse ? "#E7EBF3" : "#F3F5F9"
    activeFocusOnTab: true
    border.width: activeFocus ? 2 : 0
    border.color: "#8DB6FF"
    Behavior on color { ColorAnimation { duration: 140 } }
    Keys.onReturnPressed: choisi()
    Keys.onSpacePressed: choisi()

    Txt { id: t; x: 18; width: parent.width - 70; elide: Text.ElideRight; wrapMode: Text.NoWrap; anchors.verticalCenter: parent.verticalCenter; font.weight: Font.DemiBold }
    Rectangle {
        anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
        width: 26; height: 26; radius: 13
        color: c.pris ? "#1B66F5" : "transparent"
        border { width: c.pris ? 0 : 2; color: "#C5CDDB" }
        Image { anchors.centerIn: parent; visible: c.pris; source: "coche.svg"; sourceSize: Qt.size(16, 16) }
    }
    MouseArea { id: zone; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: c.choisi() }
}

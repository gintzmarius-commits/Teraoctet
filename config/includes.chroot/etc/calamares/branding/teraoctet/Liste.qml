// Liste a une colonne dans un bloc gris ; la ligne choisie est bleue. Le choix se donne par rang, ou par cle.
import QtQuick 2.15

Rectangle {
    id: l
    property alias model: vue.model
    property string role: "label"
    property var noms: ({})  // traductions que Calamares n'a pas
    property int choisi: -1
    property string cleChoisie: ""
    property int rangIci: -1
    signal prend(int rang, string cle)
    radius: 20
    color: "#F3F5F9"
    // Les noms des claviers ne suivent pas tout seuls un changement de langue.
    function relit() { var m = vue.model; vue.model = null; vue.model = m }
    function montre() { if (rangIci >= 0) vue.positionViewAtIndex(rangIci, ListView.Center) }
    onHeightChanged: Qt.callLater(montre)

    ListView {
        id: vue
        anchors { fill: parent; margins: 8 }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        cacheBuffer: 100000  // toutes les lignes existent : la choisie peut dire ou elle est
        delegate: Rectangle {
            readonly property bool ici: l.cleChoisie ? model.key === l.cleChoisie : index === l.choisi
            function dit() { if (ici) { l.rangIci = index; vue.positionViewAtIndex(index, ListView.Contain) } }
            onIciChanged: dit()
            Component.onCompleted: { dit(); if (ici) Qt.callLater(l.montre) }
            width: vue.width - 10
            height: 40
            radius: 14
            color: ici ? "#1B66F5" : zone.containsMouse ? "#E7EBF3" : "transparent"
            Txt { x: 14; width: parent.width - 28; elide: Text.ElideRight; wrapMode: Text.NoWrap; anchors.verticalCenter: parent.verticalCenter; text: l.noms[model[l.role]] || model[l.role] || ""; color: parent.ici ? "white" : "#10182A"; font.weight: parent.ici ? Font.DemiBold : Font.Normal }
            MouseArea { id: zone; anchors.fill: parent; hoverEnabled: true; onClicked: l.prend(index, model.key || "") }
        }
        Rectangle {
            parent: l
            anchors { right: parent.right; rightMargin: 6 }
            visible: vue.contentHeight > vue.height
            y: 8 + vue.visibleArea.yPosition * vue.height
            width: 5
            height: Math.max(30, vue.visibleArea.heightRatio * vue.height)
            radius: 2.5
            color: "#C5CDDB"
        }
    }
}

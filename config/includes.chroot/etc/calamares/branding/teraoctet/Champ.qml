// Champ de saisie : 58 px de haut, tout rond.
import QtQuick 2.15
import QtQuick.Window 2.15

Rectangle {
    id: f
    property alias text: saisie.text
    property bool secret: false
    property string invite: ""
    property alias saisie: saisie
    signal change(string texte)
    width: parent ? parent.width : 480
    height: 58
    radius: 20
    color: "#F3F5F9"
    border.width: saisie.activeFocus ? 2 : 0
    border.color: "#1B66F5"

    Txt { x: 20; anchors.verticalCenter: parent.verticalCenter; visible: !saisie.text; text: f.invite; color: "#566178"; font.pixelSize: 18 }
    TextInput {
        id: saisie
        anchors.fill: parent
        leftPadding: 20; rightPadding: 20
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        activeFocusOnTab: true
        selectByMouse: true
        color: "#10182A"
        selectionColor: "#1B66F5"
        font.family: "Figtree"
        font.pixelSize: 18
        echoMode: f.secret ? TextInput.Password : TextInput.Normal
        onTextEdited: f.change(text)
        onActiveFocusChanged: console.log("FOCUS", f.invite, activeFocus, focus)
        HoverHandler { cursorShape: Qt.IBeamCursor }
        PointHandler { onActiveChanged: console.log("FOCUS appui", f.invite, active) }
        readonly property bool fen: Window.active
        onFenChanged: console.log("FOCUS fenetre", f.invite, fen)
    }
}

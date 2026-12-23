// En bas : Precedent, ou on en est, Suivant.
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: bas
    height: 64
    color: "white"
    readonly property int etape: ViewManager.currentStepIndex
    readonly property bool fr: (ViewManager.nextLabel, etape, Qt.locale().name.substring(0, 2) === "fr")

    Bouton {
        anchors { left: parent.left; leftMargin: 40; top: parent.top }
        principal: false
        visible: ViewManager.backAndNextVisible && bas.etape > 0
        enabled: ViewManager.backEnabled
        text: bas.fr ? "Précédent" : "Back"
        onClicked: ViewManager.back()
    }
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 17
        spacing: 7
        visible: ViewManager.backAndNextVisible
        Repeater {
            model: 6
            Rectangle {
                width: index === bas.etape ? 22 : 8
                height: 8
                radius: 4
                color: index === bas.etape ? "#1B66F5" : "#CCD4E2"
                Behavior on width { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                Behavior on color { ColorAnimation { duration: 260 } }
            }
        }
    }
    Bouton {
        id: suite
        anchors { right: parent.right; rightMargin: 40; top: parent.top }
        visible: ViewManager.backAndNextVisible
        enabled: ViewManager.nextEnabled
        text: bas.etape === 5 ? (bas.fr ? "Installer" : "Install") : (bas.fr ? "Suivant" : "Next")
        onClicked: ViewManager.next()
    }
    Shortcut { sequences: ["Alt+S", "Alt+N"]; context: Qt.ApplicationShortcut; onActivated: if (suite.visible && suite.enabled) ViewManager.next() }
    Bouton {
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top }
        visible: bas.etape >= 7
        text: bas.fr ? "Redémarrer" : "Restart"
        onClicked: ViewManager.quit()
    }
}

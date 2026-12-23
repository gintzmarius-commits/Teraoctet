import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: page
    color: "white"
    property bool fr: Qt.locale().name.substring(0, 2) === "fr"
    function onActivate() { fr = Qt.locale().name.substring(0, 2) === "fr"; gauche.relit(); droite.relit(); gauche.montre(); essai.saisie.forceActiveFocus() }

    Column {
        anchors { fill: parent; margins: 24; leftMargin: parent.width / 2 - 320; rightMargin: parent.width / 2 - 320 }
        spacing: 14
        Row {
            width: parent.width
            height: parent.height - 72
            spacing: 14
            Liste { id: gauche; width: 313; height: parent.height; model: config.keyboardLayoutsModel; choisi: config.keyboardLayoutsModel.currentIndex; onPrend: config.keyboardLayoutsModel.currentIndex = rang }
            Liste { id: droite; width: 313; height: parent.height; model: config.keyboardVariantsModel; choisi: config.keyboardVariantsModel.currentIndex; onPrend: config.keyboardVariantsModel.currentIndex = rang }
        }
        Champ { id: essai; invite: page.fr ? "Essaie ici\u00a0: azerty, é, @, €" : "Try it here" }
    }
}

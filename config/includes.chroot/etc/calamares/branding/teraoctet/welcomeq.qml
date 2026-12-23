import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: page
    color: "white"
    property bool toutes: false
    property var noms: ({})  // nom anglais de la langue -> son rang
    readonly property bool fr: (config.localeIndex, Qt.locale().name.substring(0, 2) === "fr")
    readonly property var grandes: [["Français", "French"], ["English", "English"], ["Español", "Spanish"], ["Deutsch", "German"], ["Italiano", "Italian"], ["Português", "Portuguese"]]

    Repeater {
        model: config.languagesModel
        Item { Component.onCompleted: { var n = String(model.englishLabel).split(" (")[0]; if (page.noms[n] === undefined) { page.noms[n] = index; page.nomsChanged() } } }
    }
    Column {
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top }
        spacing: 0
        Image { anchors.horizontalCenter: parent.horizontalCenter; source: "logo.png"; width: 92; height: 92; sourceSize: Qt.size(184, 184) }
        Txt { anchors.horizontalCenter: parent.horizontalCenter; topPadding: 14; text: page.fr ? "Bienvenue sur Teraoctet" : "Welcome to Teraoctet"; font.pixelSize: 32; font.weight: Font.DemiBold; font.letterSpacing: -0.3 }
        Txt { anchors.horizontalCenter: parent.horizontalCenter; topPadding: 6; bottomPadding: 22; text: page.fr ? "Quelques questions, puis tout se fait tout seul." : "A few questions, then it all happens by itself."; color: "#566178"; font.pixelSize: 17 }
        Grid {
            visible: !page.toutes
            anchors.horizontalCenter: parent.horizontalCenter
            columns: 2
            spacing: 10
            Repeater {
                model: page.grandes
                Choix { titre: modelData[0]; pris: page.noms[modelData[1]] === config.localeIndex; onChoisi: config.localeIndex = page.noms[modelData[1]] }
            }
        }
        Liste {
            visible: page.toutes
            anchors.horizontalCenter: parent.horizontalCenter
            width: 480; height: 210
            model: config.languagesModel
            choisi: config.localeIndex
            onPrend: config.localeIndex = rang
        }
        Item { width: 1; height: 12 }
        Txt {
            anchors.horizontalCenter: parent.horizontalCenter
            text: page.toutes ? (page.fr ? "Les principales" : "Main languages") : (page.fr ? "Une autre langue" : "Another language")
            color: "#0D4FCE"; font.weight: Font.DemiBold
            MouseArea { anchors { fill: parent; margins: -8 } cursorShape: Qt.PointingHandCursor; onClicked: page.toutes = !page.toutes }
        }
        Txt { anchors.horizontalCenter: parent.horizontalCenter; topPadding: 12; width: 520; horizontalAlignment: Text.AlignHCenter; visible: !config.requirementsModel.satisfiedRequirements; text: config.warningMessage; color: "#B42318"; font.pixelSize: 15 }
    }
}

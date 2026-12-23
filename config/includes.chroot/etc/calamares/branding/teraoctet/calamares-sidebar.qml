// En haut de chaque page : la question, et une phrase.
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: haut
    height: 64
    color: "white"
    readonly property int etape: ViewManager.currentStepIndex
    // nextLabel change avec la langue : la ligne est donc relue au bon moment.
    readonly property bool fr: (ViewManager.nextLabel, etape, Qt.locale().name.substring(0, 2) === "fr")
    readonly property var textes: fr ? [
        ["", ""],
        ["Où habites-tu\u00a0?", "Teraoctet règle l'heure et les dates tout seul."],
        ["Quel est ton clavier\u00a0?", "Tape quelques lettres en bas pour vérifier."],
        ["Où veux-tu l'installer\u00a0?", "Rien n'est modifié avant le dernier écran."],
        ["Comment t'appelles-tu\u00a0?", "Ce nom s'affiche sur l'écran d'accueil."],
        ["Tout est prêt", "Vérifie une dernière fois. L'installation commence quand tu cliques sur Installer."],
        ["Installation en cours", "Garde le PC branché. Compte quelques minutes."]
    ] : [
        ["", ""],
        ["Where do you live?", "Teraoctet sets the time and dates for you."],
        ["Which keyboard?", "Type a few letters below to check."],
        ["Where should it go?", "Nothing changes before the last screen."],
        ["What is your name?", "It shows on the welcome screen."],
        ["Everything is ready", "Check one last time. Installation starts when you click Install."],
        ["Installing", "Keep the PC plugged in. This takes a few minutes."]
    ]
    readonly property var ici: textes[etape] || ["", ""]

    Column {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom }
        spacing: 1
        Txt { anchors.horizontalCenter: parent.horizontalCenter; text: haut.ici[0]; font.pixelSize: 30; font.weight: Font.DemiBold; font.letterSpacing: -0.3 }
        Txt { anchors.horizontalCenter: parent.horizontalCenter; text: haut.ici[1]; color: "#566178" }
    }
}

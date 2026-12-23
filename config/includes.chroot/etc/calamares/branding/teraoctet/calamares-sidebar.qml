// Panneau de gauche de l'installeur : ou on en est, et ce qu'on demande, en une phrase.
import io.calamares.ui 1.0
import io.calamares.core 1.0
import QtQuick 2.15

Item {
    id: panneau
    anchors.fill: parent

    readonly property int etape: ViewManager.currentStepIndex
    property string nom: ""
    // Les phrases sont en francais ; dans une autre langue, seul le nom de l'etape s'affiche.
    property bool francais: false
    readonly property var textes: [
        ["Bienvenue", "Quelques questions, puis Teraoctet s'installe tout seul."],
        ["Où êtes-vous\u00a0?", "Teraoctet règle l'heure et la langue selon votre ville."],
        ["Votre clavier", "Tapez quelques lettres dans la case de test pour vérifier."],
        ["Où l'installer\u00a0?", "«\u00a0Effacer le disque\u00a0» supprime tout ce qu'il contient, Windows compris."],
        ["Votre compte", "Retenez bien votre mot de passe\u00a0: il protège votre session."],
        ["Tout est bon\u00a0?", "Rien n'est encore modifié. Tout commence quand vous cliquez sur Installer."],
        ["Installation", "Comptez quelques minutes. Gardez l'ordinateur branché."],
        ["Terminé", "Cliquez sur «\u00a0Terminé\u00a0». Quand l'écran s'éteint, retirez la clé USB."]
    ]
    readonly property bool phrase: francais && etape >= 0 && etape < textes.length

    Image {
        anchors.fill: parent
        source: "panneau.png"
        fillMode: Image.PreserveAspectCrop
    }

    Column {
        x: 24
        y: 32
        width: parent.width - 2 * x
        spacing: 12

        Image {
            source: "logo.png"
            width: 60
            height: 60
            sourceSize.width: 120
            sourceSize.height: 120
        }
        Text {
            width: parent.width
            topPadding: 8
            text: panneau.phrase ? panneau.textes[panneau.etape][0] : panneau.nom
            color: "white"
            font.family: "Inter"
            font.pixelSize: 27
            font.weight: Font.Bold
            font.letterSpacing: -0.5
            wrapMode: Text.WordWrap
        }
        Text {
            width: parent.width
            visible: panneau.phrase
            text: panneau.phrase ? panneau.textes[panneau.etape][1] : ""
            color: "#E6F2FF"
            font.family: "Inter"
            font.pixelSize: 15
            lineHeight: 1.3
            wrapMode: Text.WordWrap
        }
    }

    Rectangle {
        x: 16
        width: parent.width - 2 * x
        height: liste.height + 20
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        radius: 16
        color: "#B3082350"
        border.color: "#40FFFFFF"

        Column {
            id: liste
            x: 8
            y: 10
            width: parent.width - 2 * x

            Repeater {
                model: ViewManager

                Rectangle {
                    id: ligne
                    readonly property bool courante: index === panneau.etape
                    readonly property bool faite: index < panneau.etape
                    property string nom: display
                    onNomChanged: if (index === 0) panneau.francais = nom === "Bienvenue"
                    Component.onCompleted: if (index === 0) panneau.francais = nom === "Bienvenue"

                    Binding { target: panneau; property: "nom"; value: ligne.nom; when: ligne.courante }

                    width: liste.width
                    height: 30
                    radius: 8
                    color: courante ? "#38FFFFFF" : "transparent"

                    Rectangle {
                        x: 10
                        width: 16
                        height: 16
                        radius: 8
                        anchors.verticalCenter: parent.verticalCenter
                        color: ligne.faite || ligne.courante ? "white" : "transparent"
                        border.color: ligne.faite || ligne.courante ? "white" : "#99FFFFFF"
                        border.width: 1.5

                        Image {
                            anchors.centerIn: parent
                            visible: ligne.faite
                            source: "coche-bleue.svg"
                            width: 10
                            height: 10
                            sourceSize.width: 20
                            sourceSize.height: 20
                        }
                        Rectangle {
                            anchors.centerIn: parent
                            visible: ligne.courante
                            width: 6
                            height: 6
                            radius: 3
                            color: "#0A5BD6"
                        }
                    }
                    Text {
                        x: 36
                        anchors.verticalCenter: parent.verticalCenter
                        text: ligne.nom
                        color: "white"
                        opacity: ligne.courante || ligne.faite ? 1 : 0.8
                        font.family: "Inter"
                        font.pixelSize: 14
                        font.weight: ligne.courante ? Font.DemiBold : Font.Normal
                    }
                }
            }
        }
    }
}

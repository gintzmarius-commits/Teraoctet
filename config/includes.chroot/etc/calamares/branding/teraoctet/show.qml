import QtQuick 2.15
import calamares.slideshow 1.0

Presentation {
    id: presentation

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: "#0B2A5B" }
            GradientStop { position: 1; color: "#1E86E0" }
        }
    }

    Timer {
        interval: 7000
        running: presentation.activatedInCalamares
        repeat: true
        onTriggered: presentation.goToNextSlide()
    }

    component Vue: Slide {
        property alias image: vignette.source
        property alias titre: t.text
        property alias texte: s.text

        Column {
            anchors.centerIn: parent
            width: presentation.width * 0.8
            spacing: 18
            Image { id: vignette; width: 120; height: 120; sourceSize.width: 240; sourceSize.height: 240; anchors.horizontalCenter: parent.horizontalCenter }
            Text { id: t; width: parent.width; color: "white"; font.family: "Inter"; font.pixelSize: 30; font.bold: true; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap }
            Text { id: s; width: parent.width; color: "#D6EBFF"; font.family: "Inter"; font.pixelSize: 17; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap }
        }
    }

    Vue { image: "logo.png"; titre: "Bienvenue sur Teraoctet"; texte: "L'installation prend quelques minutes. Vous n'avez rien à faire." }
    Vue { image: "file:///usr/share/teraoctet/fichiers.svg"; titre: "Vos fichiers, simplement"; texte: "Le dossier bleu du dock ouvre vos documents, vos images et vos téléchargements." }
    Vue { image: "file:///usr/share/teraoctet/logiciels.svg"; titre: "Des milliers d'applications"; texte: "Ouvrez Logiciels dans le dock : Flathub est déjà prêt, un clic suffit pour installer." }
    Vue { image: "logo.png"; titre: "Un coup d'œil au dock"; texte: "Un point signale une application ouverte. Il s'allonge et devient bleu quand elle est au premier plan." }

    function onActivate() { presentation.currentSlide = 0 }
    function onLeave() { }
}

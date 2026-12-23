import QtQuick 2.15
import calamares.slideshow 1.0

Presentation {
    id: presentation

    Rectangle {
        anchors.fill: parent
        radius: 18
        color: "#EEF5FD"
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
            width: Math.min(presentation.width * 0.8, 520)
            spacing: 14
            Image { id: vignette; width: 132; height: 132; sourceSize.width: 264; sourceSize.height: 264; anchors.horizontalCenter: parent.horizontalCenter }
            Text { id: t; width: parent.width; topPadding: 10; color: "#1D1D1F"; font.family: "Inter"; font.pixelSize: 30; font.weight: Font.Bold; font.letterSpacing: -0.6; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap }
            Text { id: s; width: parent.width; color: "#4B4B50"; font.family: "Inter"; font.pixelSize: 17; lineHeight: 1.3; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap }
        }
    }

    Vue { image: "logo.png"; titre: "Bienvenue sur Teraoctet"; texte: "L'installation prend quelques minutes. Vous n'avez rien à faire." }
    Vue { image: "file:///usr/share/teraoctet/fichiers.svg"; titre: "Vos fichiers, simplement"; texte: "Le dossier bleu du dock ouvre vos documents, vos images et vos téléchargements." }
    Vue { image: "file:///usr/share/teraoctet/logiciels.svg"; titre: "Des milliers d'applications"; texte: "Ouvrez Logiciels dans le dock\u00a0: Flathub est déjà prêt, un clic suffit pour installer." }
    Vue { image: "logo.png"; titre: "Un coup d'œil au dock"; texte: "Un point signale une application ouverte. Il s'allonge et devient bleu quand elle est au premier plan." }

    function onActivate() { presentation.currentSlide = 0 }
    function onLeave() { }
}

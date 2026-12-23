import QtQuick 2.15
import calamares.slideshow 1.0

Presentation {
    id: presentation
    readonly property bool fr: Qt.locale().name.substring(0, 2) === "fr"

    Rectangle { anchors.fill: parent; color: "white" }
    Timer { interval: 7000; running: presentation.activatedInCalamares; repeat: true; onTriggered: presentation.goToNextSlide() }

    component Vue: Slide {
        id: vue
        property alias image: vignette.source
        property alias titre: t.text
        property alias texte: s.text
        opacity: visible ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 420 } }
        Column {
            anchors.centerIn: parent
            width: Math.min(presentation.width * 0.8, 520)
            spacing: 8
            Image { id: vignette; width: 124; height: 124; sourceSize: Qt.size(248, 248); anchors.horizontalCenter: parent.horizontalCenter }
            Txt { id: t; width: parent.width; topPadding: 16; font.pixelSize: 26; font.weight: Font.DemiBold; horizontalAlignment: Text.AlignHCenter }
            Txt { id: s; width: parent.width; color: "#566178"; font.pixelSize: 17; lineHeight: 1.25; horizontalAlignment: Text.AlignHCenter }
        }
    }

    Vue { image: "logo.png"; titre: presentation.fr ? "Teraoctet s'installe" : "Teraoctet is installing"; texte: presentation.fr ? "Tu n'as rien à faire. Tu peux continuer à utiliser le PC." : "Nothing to do. You can keep using the PC." }
    Vue { image: "vignette-boutique.png"; titre: presentation.fr ? "La Boutique est prête" : "The Store is ready"; texte: presentation.fr ? "Des milliers d'applis gratuites, un clic pour installer." : "Thousands of free apps, one click to install." }
    Vue { image: "vignette-parametres.png"; titre: presentation.fr ? "Fais-le à ton goût" : "Make it yours"; texte: presentation.fr ? "Coins, dock, animations, fond d'écran\u00a0: tout se règle dans Paramètres." : "Corners, dock, animations, wallpaper: it is all in Settings." }
    Vue { image: "vignette-fichiers.png"; titre: presentation.fr ? "Le dock te suit" : "The dock follows you"; texte: presentation.fr ? "En plein écran il disparaît. Touche le bas de l'écran pour le faire revenir." : "It hides in full screen. Touch the bottom edge to bring it back." }

    function onActivate() { presentation.currentSlide = 0 }
    function onLeave() { }
}

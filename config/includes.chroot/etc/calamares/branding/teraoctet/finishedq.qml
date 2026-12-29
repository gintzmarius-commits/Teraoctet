import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: page
    color: "white"
    property bool fr: Qt.locale().name.substring(0, 2) === "fr"
    function onActivate() { fr = Qt.locale().name.substring(0, 2) === "fr" }

    Column {
        anchors.centerIn: parent
        width: 560
        spacing: 8
        Image { anchors.horizontalCenter: parent.horizontalCenter; source: "logo.png"; width: 112; height: 112; sourceSize: Qt.size(224, 224) }
        Txt { width: parent.width; topPadding: 14; horizontalAlignment: Text.AlignHCenter; font.pixelSize: 32; font.weight: Font.DemiBold
            text: config.failed ? (page.fr ? "Ça n'a pas marché" : "It did not work") : (page.fr ? "C'est installé" : "All installed") }
        Txt { width: parent.width; horizontalAlignment: Text.AlignHCenter; color: "#566178"; font.pixelSize: 17
            text: config.failed ? config.failureMessage : (page.fr ? "Clique sur Redémarrer. Quand l'écran s'éteint, retire la clé USB qui a servi à l'installer." : "Click Restart. When the screen goes dark, remove the USB drive you installed from.") }
        Txt { width: parent.width; visible: config.failed; horizontalAlignment: Text.AlignHCenter; color: "#566178"; font.pixelSize: 14; text: config.failureDetails }
    }
}

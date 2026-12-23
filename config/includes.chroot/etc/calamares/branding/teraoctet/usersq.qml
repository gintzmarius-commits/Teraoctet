import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: page
    color: "white"
    property bool fr: Qt.locale().name.substring(0, 2) === "fr"
    function onActivate() { fr = Qt.locale().name.substring(0, 2) === "fr"; nom.saisie.forceActiveFocus() }

    Column {
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 24 }
        width: 480
        spacing: 10
        Champ { id: nom; invite: page.fr ? "Ton prénom" : "Your first name"; text: config.fullName; onChange: config.setFullName(texte) }
        Champ { id: mdp; secret: true; invite: page.fr ? "Mot de passe" : "Password"; text: config.userPassword; onChange: config.setUserPassword(texte) }
        Champ { id: mdp2; secret: true; invite: page.fr ? "Le même, encore une fois" : "Same again"; text: config.userPasswordSecondary; onChange: config.setUserPasswordSecondary(texte) }
        Txt {
            width: parent.width; leftPadding: 20; rightPadding: 20; font.pixelSize: 14
            readonly property string souci: nom.text && config.loginNameStatus || (mdp.text && mdp2.text && config.userPasswordValidity !== 0 ? config.userPasswordMessage : "")
            text: souci || (config.loginName ? (page.fr ? "Nom de session\u00a0: " : "Login name: ") + config.loginName + "   ·   " + (page.fr ? "Nom du PC\u00a0: " : "PC name: ") + config.hostname : (page.fr ? "Retiens bien ton mot de passe\u00a0: il protège tout." : "Remember your password: it protects everything."))
            color: souci ? "#B42318" : "#566178"
        }
        Item {
            width: parent.width; height: 58
            Column {
                x: 20; anchors.verticalCenter: parent.verticalCenter; spacing: 1
                Txt { text: page.fr ? "Mot de passe au démarrage" : "Password at start-up"; font.weight: Font.DemiBold }
                Txt { text: page.fr ? "Sinon, le bureau s'ouvre directement" : "Otherwise the desktop opens straight away"; color: "#566178"; font.pixelSize: 14 }
            }
            Rectangle {
                readonly property bool oui: !config.doAutoLogin
                anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter }
                width: 50; height: 30; radius: 15
                color: oui ? "#1B66F5" : "#C5CDDB"
                Behavior on color { ColorAnimation { duration: 200 } }
                Rectangle { x: parent.oui ? 23 : 3; y: 3; width: 24; height: 24; radius: 12; color: "white"; Behavior on x { NumberAnimation { duration: 260; easing.type: Easing.OutBack } } }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: config.setAutoLogin(!config.doAutoLogin) }
            }
        }
    }
}

import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: page
    color: "white"
    property string region: config.currentLocation ? config.currentLocation.region : ""
    property string ville: config.currentLocation ? config.currentLocation.zone : ""
    onRegionChanged: config.regionalZonesModel.region = region
    property bool fr: Qt.locale().name.substring(0, 2) === "fr"
    readonly property var regions: fr ? { Africa: "Afrique", America: "Amérique", Antarctica: "Antarctique", Arctic: "Arctique", Asia: "Asie", Atlantic: "Atlantique", Australia: "Australie", Indian: "Océan Indien", Pacific: "Pacifique" } : ({})
    function onActivate() { fr = Qt.locale().name.substring(0, 2) === "fr"; config.regionalZonesModel.region = region; gauche.montre(); droite.montre() }

    Row {
        anchors { fill: parent; margins: 24; leftMargin: parent.width / 2 - 320; rightMargin: parent.width / 2 - 320 }
        spacing: 14
        Liste { id: gauche; width: 250; height: parent.height; model: config.regionModel; role: "name"; noms: page.regions; cleChoisie: page.region || "-"; onPrend: page.region = cle }
        Liste { id: droite; width: 376; height: parent.height; model: config.regionalZonesModel; role: "name"; cleChoisie: page.ville || "-"; onPrend: { config.setCurrentLocation(page.region, cle); page.ville = cle } }
    }
}

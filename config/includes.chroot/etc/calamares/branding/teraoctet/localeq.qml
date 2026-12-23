import io.calamares.core 1.0
import io.calamares.ui 1.0
import QtQuick 2.15

Rectangle {
    id: page
    color: "white"
    property string region: config.currentLocation ? config.currentLocation.region : ""
    property string ville: config.currentLocation ? config.currentLocation.zone : ""
    onRegionChanged: config.regionalZonesModel.region = region
    function onActivate() { config.regionalZonesModel.region = region; gauche.montre(); droite.montre() }

    Row {
        anchors { fill: parent; margins: 24; leftMargin: parent.width / 2 - 320; rightMargin: parent.width / 2 - 320 }
        spacing: 14
        Liste { id: gauche; width: 250; height: parent.height; model: config.regionModel; role: "name"; cleChoisie: page.region || "-"; onPrend: page.region = cle }
        Liste { id: droite; width: 376; height: parent.height; model: config.regionalZonesModel; role: "name"; cleChoisie: page.ville || "-"; onPrend: { config.setCurrentLocation(page.region, cle); page.ville = cle } }
    }
}

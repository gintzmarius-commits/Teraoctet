#include <QGuiApplication>
#include <QQmlApplicationEngine>
int main(int n, char **v) {
    QGuiApplication a(n, v); QQmlApplicationEngine m;
    m.loadData(R"(import QtQuick; import QtQuick.Controls; import QtQuick.Layouts
ApplicationWindow { width: 480; height: 400; visible: true
  ColumnLayout { anchors.centerIn: parent; spacing: 16
    Label { id: l; font.pixelSize: 32; Layout.alignment: Qt.AlignHCenter; function tic() { text = Qt.formatTime(new Date(), "HH:mm:ss") } Component.onCompleted: tic() }
    Repeater { model: ["Alarme", "Minuteur", "Chronomètre"]; Button { required property string modelData; text: modelData; Layout.alignment: Qt.AlignHCenter } } }
  Timer { interval: 1000; repeat: true; running: true; onTriggered: l.tic() } })");
    return a.exec();
}

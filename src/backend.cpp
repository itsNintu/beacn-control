#include "backend.h"
#include <QCoreApplication>
#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>

Backend::Backend(bool demo, QObject *parent) : QObject(parent), m_demo(demo) {
    // An explicitly opened window can precede the first USB connection.
    // Wait for systemd to bring up the socket instead of retrying on a timer.
    connect(&m_runtime, &QFileSystemWatcher::directoryChanged, this, [this](const QString &path) {
        if (m_failed && QFileInfo::exists(path + "/beacn-control.sock"))
            begin();
    });
    connect(&m_process, &QProcess::readyReadStandardOutput, this, [this] {
        QJsonDocument latest;
        while (m_process.canReadLine()) {
            const auto line = m_process.readLine();
            if (line.size() > 1024 * 1024)
                continue;
            const auto next = QJsonDocument::fromJson(line);
            // Only a confirmed last-device removal should dismiss a window.
            // A service or audio error stays visible so the user can retry.
            if (!m_demo && next.object().value("event").toString() == "unplugged") {
                emit unplugged();
                return;
            }
            if (next.isObject() && next.object().value("knobs").toArray().size() == 4)
                latest = next;
        }
        // Only a broken program writes this much without ending a line.
        if (m_process.bytesAvailable() > 2 * 1024 * 1024)
            m_process.kill();
        if (latest.isObject()) {
            if (m_failed || m_state.isEmpty()) {
                const auto paths = m_runtime.directories();
                if (!paths.isEmpty())
                    m_runtime.removePaths(paths);
            }
            m_failed = false;
            m_state = latest.object().toVariantMap();
            emit changed();
        }
    });
    connect(&m_process, &QProcess::errorOccurred, this, &Backend::failure);
    connect(&m_process, &QProcess::finished, this, &Backend::failure);
    begin();
}

Backend::~Backend() {
    m_process.disconnect(this);
    if (m_process.state() != QProcess::NotRunning) {
        m_process.write("close\n");
        m_process.closeWriteChannel();
        if (!m_process.waitForFinished(500)) {
            m_process.kill();
            m_process.waitForFinished(200);
        }
    }
}

void Backend::failure() {
    m_state.clear();
    m_failed = true;
    const auto runtime = qEnvironmentVariable("XDG_RUNTIME_DIR");
    if (!m_demo && runtime.startsWith('/') && m_runtime.directories().isEmpty())
        m_runtime.addPath(runtime);
    emit changed();
}

void Backend::begin() {
    if (m_process.state() != QProcess::NotRunning)
        return;
    m_failed = false;
    m_process.start(QCoreApplication::applicationDirPath() + "/beacnctl",
                    {m_demo ? QStringLiteral("demo") : QStringLiteral("watch")});
    emit changed();
}

void Backend::send(const QVariantMap &request) {
    if (m_process.state() == QProcess::Running) {
        m_process.write(QJsonDocument::fromVariant(request).toJson(QJsonDocument::Compact) + '\n');
    }
}

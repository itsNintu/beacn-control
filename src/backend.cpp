#include "backend.h"
#include <QCoreApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>

Backend::Backend(bool demo, QObject *parent) : QObject(parent), m_demo(demo) {
    connect(&m_process, &QProcess::readyReadStandardOutput, this, [this] {
        QJsonDocument latest;
        while (m_process.canReadLine()) {
            const auto line = m_process.readLine();
            if (line.size() > 1024 * 1024)
                continue;
            const auto next = QJsonDocument::fromJson(line);
            if (next.isObject() && next.object().value("knobs").toArray().size() == 4)
                latest = next;
        }
        if (latest.isObject()) {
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

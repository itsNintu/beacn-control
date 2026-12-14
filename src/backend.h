#pragma once
#include <QFileSystemWatcher>
#include <QObject>
#include <QProcess>
#include <QVariantMap>

// Both hosts use the same local JSON-lines protocol.
class Backend final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantMap state READ state NOTIFY changed)
    Q_PROPERTY(bool failed READ failed NOTIFY changed)
public:
    explicit Backend(bool demo, QObject *parent = nullptr);
    ~Backend() override;
    QVariantMap state() const { return m_state; }
    bool failed() const { return m_failed; }
    Q_INVOKABLE void begin();
    Q_INVOKABLE void send(const QVariantMap &request);
signals:
    void changed();
    void unplugged();
private:
    void failure();
    QProcess m_process;
    QFileSystemWatcher m_runtime;
    QVariantMap m_state;
    bool m_demo;
    bool m_failed = false;
};

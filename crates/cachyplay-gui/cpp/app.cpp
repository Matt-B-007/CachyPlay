// SPDX-License-Identifier: GPL-3.0-or-later
#include "cachyplay/app.h"

#include <QtCore/QFile>
#include <QtCore/QMutex>
#include <QtCore/QStringList>
#include <QtCore/QSettings>
#include <QtCore/QStandardPaths>
#include <QtGui/QFont>
#include <QtGui/QPalette>
#include <QtCore/QUrl>
#include <QtGui/QIcon>
#include <QtGui/QMouseEvent>
#include <QtGui/QPointingDevice>
#include <QtGui/QWindow>
#include <QtQml/QQmlApplicationEngine>
#include <QtQuickControls2/QQuickStyle>
#include <QtWidgets/QApplication>

// Qt's warnings, kept for CachyPlay's log until the window's watcher takes them.
namespace {
QMutex warningsLock;
QStringList pendingWarnings;
// At most this many per run reach the log (a warning repeating every frame mustn't fill it).
int warningsLeft = 500;
QtMessageHandler previousHandler = nullptr;

void keepWarning(QtMsgType type, const QMessageLogContext &where, const QString &text)
{
    if (type == QtWarningMsg || type == QtCriticalMsg || type == QtFatalMsg) {
        QMutexLocker lock(&warningsLock);
        if (warningsLeft > 0) {
            --warningsLeft;
            QString line = text;
            // QML warnings already start with their file; others get it when Qt knows it.
            if (where.file && !text.startsWith(QStringLiteral("qrc:"))) {
                line = QStringLiteral("%1:%2: %3").arg(QString::fromUtf8(where.file)).arg(where.line).arg(text);
            }
            pendingWarnings << line.simplified();
        }
    }
    if (previousHandler) {
        previousHandler(type, where, text);
    }
}
} // namespace

QString takeWindowWarnings()
{
    QMutexLocker lock(&warningsLock);
    const QString out = pendingWarnings.join(QLatin1Char('\n'));
    pendingWarnings.clear();
    return out;
}

int runWindow()
{
    previousHandler = qInstallMessageHandler(keepWarning);
    static int argc = 1;
    static char name[] = "cachyplay-gui";
    static char *argv[] = {name, nullptr};
    // A QApplication (not just QGuiApplication): Plasma's own control style needs it.
    QApplication app(argc, argv);
    // Matches the menu entry's StartupWMClass, so X11 docks group the window with its icon.
    app.setApplicationName(QStringLiteral("cachyplay-gui"));
    app.setApplicationDisplayName(QStringLiteral("CachyPlay"));
    app.setOrganizationName(QStringLiteral("cachyplay"));
    // Wayland finds the window's icon and name through the menu entry with this name.
    app.setDesktopFileName(QStringLiteral("io.github.matt-b-007.cachyplay"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("io.github.matt-b-007.cachyplay"),
                                       QIcon(QStringLiteral(":/cachyplay/logo.svg"))));
    // Controls look like the rest of Plasma (Breeze), unless the person picked another style.
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE")) {
        QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));
    }
    // CACHYPLAY_TEXT_SCALE=1.5: text half as big again, for the window check (like a person's
    // larger font setting; QT_FONT_DPI doesn't reach the offscreen display the check uses).
    bool scaled = false;
    const double textScale = qEnvironmentVariable("CACHYPLAY_TEXT_SCALE").toDouble(&scaled);
    if (scaled && textScale > 0.5 && textScale < 4.0) {
        QFont f = app.font();
        if (f.pointSizeF() > 0) {
            f.setPointSizeF(f.pointSizeF() * textScale);
        } else {
            f.setPixelSize(int(f.pixelSize() * textScale));
        }
        app.setFont(f);
    }
    QQmlApplicationEngine engine;
    // Main.qml, or NotCachyOS.qml on a system CachyPlay isn't made for (set by main.rs).
    const QString root = qEnvironmentVariable("CACHYPLAY_WINDOW") == QStringLiteral("NotCachyOS.qml")
        ? QStringLiteral("NotCachyOS.qml")
        : QStringLiteral("Main.qml");
    engine.load(QUrl(QStringLiteral("qrc:/qt/qml/CachyPlay/") + root));
    if (engine.rootObjects().isEmpty()) {
        return 3;
    }
    return app.exec();
}

bool resourceExists(const QString &path)
{
    return QFile::exists(path);
}

void pressAt(double x, double y, bool down)
{
    QWindow *window = nullptr;
    for (QWindow *w : QGuiApplication::topLevelWindows())
        if (w->isVisible() && w->inherits("QQuickWindow")) {
            window = w;
            break;
        }
    if (!window)
        return;
    const auto send = [window](QEvent::Type type, QPointF at, Qt::MouseButton button, Qt::MouseButtons held) {
        QMouseEvent e(type, at, at, window->mapToGlobal(at), button, held, Qt::NoModifier);
        QCoreApplication::sendEvent(window, &e);
    };
    if (down) {
        const QPointF at(x, y);
        send(QEvent::MouseMove, at, Qt::NoButton, Qt::NoButton);
        send(QEvent::MouseButtonPress, at, Qt::LeftButton, Qt::LeftButton);
    } else {
        const QPointF away(-50, -50);
        send(QEvent::MouseMove, away, Qt::NoButton, Qt::LeftButton);
        send(QEvent::MouseButtonRelease, away, Qt::LeftButton, Qt::NoButton);
    }
}

// One colour from a Plasma colour scheme file ("r,g,b").
static QColor schemeColor(QSettings &s, const QString &group, const QString &key)
{
    const QStringList rgb = s.value(QStringLiteral("Colors:%1/%2").arg(group, key)).toStringList();
    return rgb.size() >= 3 ? QColor(rgb[0].toInt(), rgb[1].toInt(), rgb[2].toInt()) : QColor();
}

void applyColorScheme(const QString &which)
{
    QString file;
    if (which == QLatin1String("dark") || which == QLatin1String("light")) {
        file = QStandardPaths::locate(QStandardPaths::GenericDataLocation,
                                      which == QLatin1String("dark") ? QStringLiteral("color-schemes/BreezeDark.colors")
                                                                     : QStringLiteral("color-schemes/BreezeLight.colors"));
    } else {
        // System: the scheme Plasma uses (System Settings > Colors), applied the same way, so
        // coming back from Dark or Light restores it fully without a restart.
        const QString globals = QStandardPaths::locate(QStandardPaths::GenericConfigLocation, QStringLiteral("kdeglobals"));
        if (!globals.isEmpty()) {
            QSettings g(globals, QSettings::IniFormat);
            const QString name = g.value(QStringLiteral("General/ColorScheme")).toString();
            if (!name.isEmpty()) {
                file = QStandardPaths::locate(QStandardPaths::GenericDataLocation,
                                              QStringLiteral("color-schemes/%1.colors").arg(name));
            }
        }
    }
    // Plasma's control style and Kirigami read their colours from this scheme file.
    qApp->setProperty("KDE_COLOR_SCHEME_PATH", file);
    if (file.isEmpty()) {
        QGuiApplication::setPalette(QPalette());
        return;
    }
    QSettings s(file, QSettings::IniFormat);
    QPalette p;
    const auto set = [&](QPalette::ColorRole role, const QString &group, const QString &key) {
        const QColor c = schemeColor(s, group, key);
        if (c.isValid()) {
            p.setColor(QPalette::All, role, c);
        }
    };
    set(QPalette::Window, QStringLiteral("Window"), QStringLiteral("BackgroundNormal"));
    set(QPalette::WindowText, QStringLiteral("Window"), QStringLiteral("ForegroundNormal"));
    set(QPalette::Base, QStringLiteral("View"), QStringLiteral("BackgroundNormal"));
    set(QPalette::AlternateBase, QStringLiteral("View"), QStringLiteral("BackgroundAlternate"));
    set(QPalette::Text, QStringLiteral("View"), QStringLiteral("ForegroundNormal"));
    set(QPalette::Button, QStringLiteral("Button"), QStringLiteral("BackgroundNormal"));
    set(QPalette::ButtonText, QStringLiteral("Button"), QStringLiteral("ForegroundNormal"));
    set(QPalette::Highlight, QStringLiteral("Selection"), QStringLiteral("BackgroundNormal"));
    set(QPalette::HighlightedText, QStringLiteral("Selection"), QStringLiteral("ForegroundNormal"));
    set(QPalette::ToolTipBase, QStringLiteral("Tooltip"), QStringLiteral("BackgroundNormal"));
    set(QPalette::ToolTipText, QStringLiteral("Tooltip"), QStringLiteral("ForegroundNormal"));
    set(QPalette::Link, QStringLiteral("View"), QStringLiteral("ForegroundLink"));
    set(QPalette::PlaceholderText, QStringLiteral("View"), QStringLiteral("ForegroundInactive"));
    const QColor muted = schemeColor(s, QStringLiteral("View"), QStringLiteral("ForegroundInactive"));
    if (muted.isValid()) {
        p.setColor(QPalette::Disabled, QPalette::Text, muted);
        p.setColor(QPalette::Disabled, QPalette::WindowText, muted);
        p.setColor(QPalette::Disabled, QPalette::ButtonText, muted);
    }
    QGuiApplication::setPalette(p);
}

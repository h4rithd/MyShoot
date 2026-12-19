// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)
//
// MyShoot entry point. MyShoot always runs in the background with a tray
// icon and a global shortcut. Starting it again while it runs takes a
// screenshot, so a desktop shortcut can simply run `myshoot`.
//
// MyShoot is derived from Flameshot (https://github.com/flameshot-org/flameshot).

#include <kdsingleapplication.h>
#ifdef Q_OS_UNIX
#include "core/signaldaemon.h"
#include <csignal>
#endif

#include "config/styleoverride.h"
#include "core/controller.h"
#include "core/daemon.h"

#if defined(Q_OS_MACOS)
#include <cstdlib>
#include <mach-o/dyld.h>
#include <unistd.h>
#endif

#include <QApplication>
#include <QDataStream>
#include <QIODevice>

// Required for saving button list QList<CaptureTool::Type>
Q_DECLARE_METATYPE(QList<int>)

static const char* kAppId = MYSHOOT_APP_ID;

#if defined(Q_OS_UNIX)
static void setupUnixSignalHandlers()
{
    struct sigaction sint = {}, term = {};

    sint.sa_handler = SignalDaemon::intSignalHandler;
    sigemptyset(&sint.sa_mask);
    sint.sa_flags = SA_RESTART;
    sigaction(SIGINT, &sint, nullptr);

    term.sa_handler = SignalDaemon::termSignalHandler;
    sigemptyset(&term.sa_mask);
    term.sa_flags = SA_RESTART;
    sigaction(SIGTERM, &term, nullptr);
}
#endif

#if defined(Q_OS_MACOS)
// A capture briefly needs a few full-resolution copies of the screen. By
// default the macOS allocator keeps that freed memory cached, so the idle
// background process would stay at 100+ MB after the first capture. The
// space-efficient allocator returns it to the system. The setting only
// takes effect at process start, so re-launch once with it.
static void useSpaceEfficientAllocator(char* argv[])
{
    if (std::getenv("MallocSpaceEfficient") != nullptr) {
        return;
    }
    setenv("MallocSpaceEfficient", "1", 1);
    char path[4096];
    uint32_t size = sizeof(path);
    if (_NSGetExecutablePath(path, &size) == 0) {
        execv(path, argv);
    }
    // If execv fails we simply carry on with the default allocator.
}
#endif

int main(int argc, char* argv[])
{
#if defined(Q_OS_MACOS)
    useSpaceEfficientAllocator(argv);
#endif
    qRegisterMetaType<QList<int>>();

    QCoreApplication::setApplicationVersion(APP_VERSION);
    QCoreApplication::setApplicationName(QStringLiteral("MyShoot"));
    QCoreApplication::setOrganizationName(QStringLiteral("MyShoot"));

    QApplication app(argc, argv);

#if defined(Q_OS_UNIX)
    setupUnixSignalHandlers();
    auto signalDaemon = SignalDaemon();
#endif

    KDSingleApplication single(QString::fromLatin1(kAppId));
    if (!single.isPrimaryInstance()) {
        // MyShoot is already running: ask it to take a screenshot.
        QByteArray data;
        QDataStream stream(&data, QIODevice::WriteOnly);
        stream << QStringLiteral("capture");
        single.sendMessage(data);
        return 0;
    }

#if defined(Q_OS_WIN)
    QApplication::setStyle("Fusion");
#else
    QApplication::setStyle(new StyleOverride);
#endif
    QCoreApplication::setAttribute(Qt::AA_DontCreateNativeWidgetSiblings, true);

    auto* controller = Controller::instance();
    Daemon::start();
    controller->registerGlobalHotkey();
    QObject::connect(&single,
                     &KDSingleApplication::messageReceived,
                     Daemon::instance(),
                     &Daemon::messageReceivedFromSecondaryInstance);
    return app.exec();
}

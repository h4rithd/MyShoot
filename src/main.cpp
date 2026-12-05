// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors
//
// MyShoot entry point.
//
//   myshoot            start the background daemon (tray icon + global hotkey)
//   myshoot gui        take a screenshot now (copied to the clipboard)
//   myshoot config     open the settings window
//
// MyShoot is derived from Flameshot (https://github.com/flameshot-org/flameshot).

#include <kdsingleapplication.h>
#ifdef Q_OS_UNIX
#include "core/signaldaemon.h"
#include <csignal>
#endif

#include "cli/commandlineparser.h"
#include "config/styleoverride.h"
#include "core/capturerequest.h"
#include "core/flameshot.h"
#include "core/flameshotdaemon.h"
#include "utils/abstractlogger.h"
#include "utils/confighandler.h"

#if defined(Q_OS_MACOS)
#include <cstdlib>
#include <mach-o/dyld.h>
#include <unistd.h>
#endif

#if !(defined(Q_OS_MACOS) || defined(Q_OS_WIN))
#include "core/flameshotdbusadapter.h"
#include <QDBusConnection>
#include <QDBusMessage>
#endif

#include <QApplication>
#include <QDataStream>
#include <QIODevice>
#include <QSharedMemory>
#include <QTimer>

// Required for saving button list QList<CaptureTool::Type>
Q_DECLARE_METATYPE(QList<int>)

static const char* kAppId = "io.github.myshoot.MyShoot";

#if defined(Q_OS_UNIX)
static int setupUnixSignalHandlers()
{
    struct sigaction sint, term;

    sint.sa_handler = SignalDaemon::intSignalHandler;
    sigemptyset(&sint.sa_mask);
    sint.sa_flags = SA_RESTART;
    if (sigaction(SIGINT, &sint, nullptr)) {
        return 1;
    }

    term.sa_handler = SignalDaemon::termSignalHandler;
    sigemptyset(&term.sa_mask);
    term.sa_flags = SA_RESTART;
    if (sigaction(SIGTERM, &term, nullptr)) {
        return 2;
    }
    return 0;
}
#endif

static void configureApp()
{
#if defined(Q_OS_WIN)
    QApplication::setStyle("Fusion");
#else
    QApplication::setStyle(new StyleOverride);
#endif
    QCoreApplication::instance()->setAttribute(
      Qt::AA_DontCreateNativeWidgetSiblings, true);
}

static int requestCaptureAndWait(const CaptureRequest& req)
{
    Flameshot* core = Flameshot::instance();
    core->requestCapture(req);
    QObject::connect(core, &Flameshot::captureTaken, [&](const QPixmap&) {
#if defined(Q_OS_MACOS)
        if (!FlameshotDaemon::isThisInstanceHostingWidgets()) {
            qApp->exit(E_OK);
        }
#else
        if (FlameshotDaemon::instance() == nullptr) {
            qApp->exit(E_OK);
        }
#endif
    });
    QObject::connect(
      core, &Flameshot::captureFailed, []() { qApp->exit(E_ABORTED); });
    return qApp->exec();
}

static QSharedMemory* guiMutexLock()
{
    QString key = QStringLiteral("io.github.myshoot.MyShoot-gui-") + APP_VERSION;
    auto* shm = new QSharedMemory(key);
#ifdef Q_OS_UNIX
    // Destroy shared memory if the last instance crashed on Unix
    shm->attach();
    delete shm;
    shm = new QSharedMemory(key);
#endif
    if (!shm->create(1)) {
        delete shm;
        return nullptr;
    }
    return shm;
}

static int runDaemon(int argc, char* argv[])
{
    QApplication app(argc, argv);

#if defined(Q_OS_UNIX)
    setupUnixSignalHandlers();
    auto signalDaemon = SignalDaemon();
#endif
    auto kdsa = KDSingleApplication(QString::fromLatin1(kAppId));

    if (!kdsa.isPrimaryInstance()) {
#if defined(Q_OS_MACOS) || defined(Q_OS_WIN)
        // MyShoot is already running: launching it again takes a screenshot.
        QByteArray data;
        QDataStream stream(&data, QIODevice::WriteOnly);
        stream << QStringLiteral("capture");
        kdsa.sendMessage(data);
#endif
        return 0;
    }

    configureApp();
    auto* core = Flameshot::instance();
    FlameshotDaemon::start();
    core->registerGlobalHotkey();

#if defined(Q_OS_MACOS) || defined(Q_OS_WIN)
    QObject::connect(&kdsa,
                     &KDSingleApplication::messageReceived,
                     FlameshotDaemon::instance(),
                     &FlameshotDaemon::messageReceivedFromSecondaryInstance);
#else
    new FlameshotDBusAdapter(core);
    QDBusConnection dbus = QDBusConnection::sessionBus();
    if (!dbus.isConnected()) {
        AbstractLogger::error() << QObject::tr("Unable to connect via DBus");
    }
    dbus.registerObject(QStringLiteral("/"), core);
    dbus.registerService(QString::fromLatin1(kAppId));
#endif
    return qApp->exec();
}

#if defined(Q_OS_MACOS)
// A capture briefly needs a few full-resolution copies of the screen. By
// default the macOS allocator keeps that freed memory cached, so the idle
// background process would stay at 100+ MB after the first capture. The
// space-efficient allocator returns it to the system (about 15 MB idle).
// The setting only takes effect at process start, so re-launch once with it.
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

    // No arguments: run in the background (tray icon + global hotkey).
    if (argc == 1) {
        return runDaemon(argc, argv);
    }

    // Command line
    auto* cliApp = new QCoreApplication(argc, argv);
    Q_UNUSED(cliApp)

    CommandLineParser parser;
    parser.setDescription(QObject::tr(
      "MyShoot: a minimal, offline screenshot tool. Every capture is "
      "copied to the clipboard; nothing is saved to disk.\n"
      "Inspired by Flameshot (https://github.com/flameshot-org/flameshot)."));
    parser.setGeneralErrorMessage(QObject::tr("See") + " myshoot --help.");

    CommandArgument guiArgument(
      QStringLiteral("gui"),
      QObject::tr("Select an area and copy it to the clipboard."));
    CommandArgument configArgument(QStringLiteral("config"),
                                   QObject::tr("Open the settings window."));
    CommandOption delayOption({ "d", "delay" },
                              QObject::tr("Delay time in milliseconds"),
                              QStringLiteral("milliseconds"));
    const QString delayErr =
      QObject::tr("Invalid delay, it must be a number greater than 0");
    delayOption.addChecker(
      [](const QString& v) -> bool {
          bool ok = false;
          int value = v.toInt(&ok);
          return ok && value >= 0;
      },
      delayErr);

    parser.AddArgument(guiArgument);
    parser.AddArgument(configArgument);
    auto helpOption = parser.addHelpOption();
    auto versionOption = parser.addVersionOption();
    parser.AddOptions({ delayOption }, guiArgument);

    int exitCode = 0;
    if (!parser.parse(qApp->arguments())) {
        delete qApp;
        return 1;
    }

    Flameshot::setOrigin(Flameshot::CLI);
    if (parser.isSet(helpOption) || parser.isSet(versionOption)) {
        // already printed by the parser
    } else if (parser.isSet(guiArgument)) {
        delete QCoreApplication::instance();
        new QApplication(argc, argv);
        configureApp();

        auto* mutex = guiMutexLock();
        if (!mutex) {
            return 1;
        }
        QObject::connect(qApp, &QCoreApplication::aboutToQuit, qApp, [mutex]() {
            mutex->detach();
            delete mutex;
        });

        uint delay = parser.value(delayOption).toUInt();
        exitCode = requestCaptureAndWait(Flameshot::clipboardRequest(delay));
    } else if (parser.isSet(configArgument)) {
        delete QCoreApplication::instance();
        new QApplication(argc, argv);
        configureApp();
        QObject::connect(
          qApp, &QApplication::lastWindowClosed, qApp, &QApplication::quit);
        Flameshot::instance()->config();
        exitCode = qApp->exec();
    }

    delete qApp;
    return exitCode;
}

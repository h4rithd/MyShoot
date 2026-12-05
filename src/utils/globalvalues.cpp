// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#include "globalvalues.h"

#include <QApplication>
#include <QFontMetrics>
#include <QGuiApplication>
#include <QPalette>
#include <QStyleHints>

int GlobalValues::buttonBaseSize()
{
    return QFontMetrics(qApp->font()).lineSpacing() * 2.2;
}

QString GlobalValues::versionInfo()
{
    return QStringLiteral("MyShoot " APP_VERSION " (" MYSHOOT_GIT_HASH ")"
                          "\nCompiled with Qt " QT_VERSION_STR);
}

QString GlobalValues::iconPath()
{
    return { ":img/brand/myshoot.svg" };
}

QString GlobalValues::trayIconPath()
{
#if defined(Q_OS_MACOS)
    // Used as a template (mask) image so macOS tints it for light/dark menus.
    return { ":img/brand/myshoot-tray.svg" };
#elif defined(Q_OS_WIN)
    return { ":img/brand/myshoot-64.png" };
#else
    // Most Linux panels are dark; follow the system scheme when known.
    if (QGuiApplication::styleHints()->colorScheme() == Qt::ColorScheme::Light) {
        return { ":img/brand/myshoot-tray.svg" };
    }
    return { ":img/brand/myshoot-tray-white.svg" };
#endif
}

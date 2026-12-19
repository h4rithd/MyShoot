// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors

#pragma once

#include <QString>
#include <QWidget>

class QPixmap;

// The folder screenshots are saved to (Pictures/MyShoot unless changed).
QString screenshotFolder();
// Save as PNG under a new, unique name; never overwrites a file.
bool saveToFile(const QPixmap& capture, QString* savedPath);
void saveToClipboardMime(const QPixmap& capture, const QString& imageType);
void saveToClipboard(const QPixmap& capture);
// GNOME Wayland: keeps the widget alive until clipboard data is fetched
bool saveToClipboardGnomeWorkaround(const QPixmap& pixmap, QWidget* keepAlive);

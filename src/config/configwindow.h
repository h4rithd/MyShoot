// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#pragma once

#include <QWidget>

class QCheckBox;

// A single, compact settings page: behaviour toggles, the capture shortcut
// and the "About / credits" section.
class ConfigWindow : public QWidget
{
    Q_OBJECT
public:
    explicit ConfigWindow(QWidget* parent = nullptr);

protected:
    void keyPressEvent(QKeyEvent* e) override;

private:
    QCheckBox* addToggle(class QVBoxLayout* layout,
                         const QString& title,
                         const QString& subtitle,
                         bool checked);
};

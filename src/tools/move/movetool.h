// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#pragma once

#include "tools/abstractactiontool.h"

// Selected while you want to move or resize the selection itself.
class MoveTool : public AbstractActionTool
{
    Q_OBJECT
public:
    explicit MoveTool(QObject* parent = nullptr);

    bool closeOnButtonPressed() const override { return false; }
    bool isSelectable() const override { return true; }
    QIcon icon(const QColor& background, bool inEditor) const override;
    QString name() const override;
    QString description() const override;
    CaptureTool* copy(QObject* parent = nullptr) override;

protected:
    CaptureTool::Type type() const override;

public slots:
    void pressed(CaptureContext& context) override;
};

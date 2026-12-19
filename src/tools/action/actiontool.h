// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#pragma once

#include "tools/abstractactiontool.h"

// One class for the toolbar's one-click buttons: Undo, Pin, Save and Copy.
// Pressing one asks the capture widget to do the matching action.
class ActionTool : public AbstractActionTool
{
    Q_OBJECT
public:
    explicit ActionTool(CaptureTool::Type type, QObject* parent = nullptr);

    bool closeOnButtonPressed() const override;
    QIcon icon(const QColor& background, bool inEditor) const override;
    QString name() const override;
    QString description() const override;
    CaptureTool* copy(QObject* parent = nullptr) override;

protected:
    CaptureTool::Type type() const override { return m_type; }

public slots:
    void pressed(CaptureContext& context) override;

private:
    CaptureTool::Type m_type;
};

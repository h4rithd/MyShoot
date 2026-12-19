// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#pragma once

#include "tools/abstractpathtool.h"

// Freehand highlighter: a wide, translucent stroke that keeps text readable.
class MarkerTool : public AbstractPathTool
{
    Q_OBJECT
public:
    explicit MarkerTool(QObject* parent = nullptr);

    QIcon icon(const QColor& background, bool inEditor) const override;
    QString name() const override;
    QString description() const override;
    QRect mousePreviewRect(const CaptureContext& context) const override;
    CaptureTool* copy(QObject* parent = nullptr) override;
    void process(QPainter& painter, const QPixmap& pixmap) override;
    void paintMousePreview(QPainter& painter,
                           const CaptureContext& context) override;
    // The size the user picked (the stroke itself is wider).
    int size() const override;

protected:
    CaptureTool::Type type() const override;

public slots:
    void drawStart(const CaptureContext& context) override;
    void pressed(CaptureContext& context) override;
    void onSizeChanged(int size) override;
};

// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors

#include "selectiontool.h"

#include <QPainter>

SelectionTool::SelectionTool(QObject* parent)
  : AbstractTwoPointTool(parent)
{
    m_supportsDiagonalAdj = true;
}

bool SelectionTool::closeOnButtonPressed() const
{
    return false;
}

QIcon SelectionTool::icon(const QColor& background, bool inEditor) const
{
    Q_UNUSED(inEditor)
    return QIcon(iconPath(background) + "square-outline.svg");
}
QString SelectionTool::name() const
{
    return tr("Rectangular Selection");
}

CaptureTool::Type SelectionTool::type() const
{
    return CaptureTool::TYPE_SELECTION;
}

QString SelectionTool::description() const
{
    return tr("Set Selection as the paint tool");
}

CaptureTool* SelectionTool::copy(QObject* parent)
{
    auto* tool = new SelectionTool(parent);
    copyParams(this, tool);
    return tool;
}

void SelectionTool::process(QPainter& painter, const QPixmap& pixmap)
{
    Q_UNUSED(pixmap)
    // Build the outline as a ring (outer rounded rect minus inner rounded
    // rect) so both the outer and the inner corners are rounded, whatever
    // the line thickness.
    const QRectF r = QRectF(QRect(points().first, points().second)).normalized();
    const qreal half = qMax<qreal>(size(), 1) / 2.0;
    QPainterPath ring =
      myShootRoundedRect(r.adjusted(-half, -half, half, half));
    const QRectF inner = r.adjusted(half, half, -half, -half);
    if (inner.width() > 0 && inner.height() > 0) {
        ring = ring.subtracted(myShootRoundedRect(inner));
    }
    painter.save();
    painter.setRenderHint(QPainter::Antialiasing);
    painter.fillPath(ring, color());
    painter.restore();
}

void SelectionTool::pressed(CaptureContext& context)
{
    Q_UNUSED(context)
}

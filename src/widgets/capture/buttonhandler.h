// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#pragma once

#include "capturetoolbutton.h"
#include <QObject>
#include <QPointer>
#include <QRect>
#include <QVector>

class QWidget;

/**
 * Lays the toolbar out as one floating "dock": a rounded dark bar placed
 * under the selection, above it when there is no room below, or inside the
 * selection as a last resort. The dock holds groups of widgets (tools,
 * colours, undo, actions) with a thin separator between groups.
 */
class ButtonHandler : public QObject
{
    Q_OBJECT
public:
    explicit ButtonHandler(QObject* parent = nullptr);

    bool isVisible() const;
    bool buttonsAreInside() const;
    size_t size() const;

    void setGroups(const QVector<QVector<QWidget*>>& groups);
    bool contains(const QPoint& p) const;
    void updateScreenRegions(const QVector<QRect>& rects);
    void updateScreenRegions(const QRect& rect);

public slots:
    void updatePosition(const QRect& selection);
    void hide();
    void show();

private:
    QRect regionFor(const QRect& selection) const;
    QSize dockSize() const;

    QVector<QVector<QWidget*>> m_groups;
    QVector<QWidget*> m_separators;
    QVector<QRect> m_screenRegions;
    QPointer<QWidget> m_background;
    QRect m_dockRect;
    bool m_buttonsAreInside;
    bool m_visible;
};

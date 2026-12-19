// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#pragma once

#include <QColor>
#include <QWidget>

// A round colour swatch shown in the capture dock. The custom slot has a
// rainbow ring and opens the colour picker when clicked.
class ColorDot : public QWidget
{
    Q_OBJECT
public:
    explicit ColorDot(const QColor& color, QWidget* parent = nullptr);

    QColor color() const { return m_color; }
    void setColor(const QColor& color);
    void setSelected(bool selected);
    void setCustom(bool custom);
    bool isCustom() const { return m_custom; }

signals:
    void picked(const QColor& color);

protected:
    void paintEvent(QPaintEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void enterEvent(QEnterEvent* event) override;
    void leaveEvent(QEvent* event) override;

private:
    QColor m_color;
    bool m_selected = false;
    bool m_hovered = false;
    bool m_custom = false;
};

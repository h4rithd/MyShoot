// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#include "sidepanelwidget.h"
#include "utils/confighandler.h"
#include "widgets/capture/colordot.h"

#include <QCheckBox>
#include <QHBoxLayout>
#include <QLabel>
#include <QSlider>
#include <QVBoxLayout>

SidePanelWidget::SidePanelWidget(QPixmap* p, QWidget* parent)
  : QWidget(parent)
  , m_layout(new QVBoxLayout(this))
  , m_pixmap(p)
{
    m_layout->setSpacing(10);

    // Tool size
    auto* sizeRow = new QHBoxLayout();
    sizeRow->addWidget(new QLabel(tr("Size"), this));
    m_toolSizeSpin = new QSpinBox(this);
    m_toolSizeSpin->setRange(1, maxToolSize);
    m_toolSizeSpin->setSizePolicy(QSizePolicy::Fixed, QSizePolicy::Fixed);
    sizeRow->addStretch();
    sizeRow->addWidget(m_toolSizeSpin);
    m_layout->addLayout(sizeRow);

    m_toolSizeSlider = new QSlider(Qt::Horizontal, this);
    m_toolSizeSlider->setRange(1, maxToolSize);
    m_toolSizeSlider->setMinimumWidth(minSliderWidth);
    m_layout->addWidget(m_toolSizeSlider);

    // Colour: the fixed MyShoot palette
    m_layout->addWidget(new QLabel(tr("Colour"), this));
    auto* colorRow = new QHBoxLayout();
    colorRow->setSpacing(4);
    for (const QColor& c : ConfigHandler::userColors()) {
        auto* dot = new ColorDot(c, this);
        dot->setFixedSize(dot->size());
        connect(dot, &ColorDot::picked, this, &SidePanelWidget::colorChanged);
        m_dots << dot;
        colorRow->addWidget(dot);
    }
    colorRow->addStretch();
    m_layout->addLayout(colorRow);

    // Grid
    auto* gridRow = new QHBoxLayout();
    m_gridCheck = new QCheckBox(tr("Show grid"), this);
    m_gridSizeSpin = new QSpinBox(this);
    m_gridSizeSpin->setRange(5, 50);
    m_gridSizeSpin->setSingleStep(5);
    m_gridSizeSpin->setValue(10);
    m_gridSizeSpin->setDisabled(true);
    m_gridSizeSpin->setSizePolicy(QSizePolicy::Fixed, QSizePolicy::Fixed);
    gridRow->addWidget(m_gridCheck);
    gridRow->addStretch();
    gridRow->addWidget(m_gridSizeSpin);
    m_layout->addLayout(gridRow);

    connect(m_toolSizeSpin,
            qOverload<int>(&QSpinBox::valueChanged),
            this,
            &SidePanelWidget::toolSizeChanged);
    connect(m_toolSizeSlider,
            &QSlider::valueChanged,
            this,
            &SidePanelWidget::toolSizeChanged);
    connect(this,
            &SidePanelWidget::toolSizeChanged,
            this,
            &SidePanelWidget::onToolSizeChanged);
    connect(m_gridCheck, &QCheckBox::clicked, this, [this](bool b) {
        m_gridSizeSpin->setEnabled(b);
        emit displayGridChanged(b);
    });
    connect(m_gridSizeSpin,
            qOverload<int>(&QSpinBox::valueChanged),
            this,
            &SidePanelWidget::gridSizeChanged);
}

void SidePanelWidget::onColorChanged(const QColor& color)
{
    m_color = color;
    for (auto* dot : m_dots) {
        dot->setSelected(dot->color() == color);
    }
}

void SidePanelWidget::onToolSizeChanged(int t)
{
    m_toolSize = qBound(0, t, maxToolSize);
    m_toolSizeSlider->setValue(m_toolSize);
    m_toolSizeSpin->setValue(m_toolSize);
}

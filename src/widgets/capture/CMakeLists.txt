# Required to generate MOC
target_sources(
        myshoot
        PRIVATE buttonhandler.h
        colordot.h
        capturebutton.h
        capturetoolbutton.h
        capturewidget.h
        hexcolorpicker.h
        hovereventfilter.h
        overlaymessage.h
        selectionwidget.h
        magnifierwidget.h
        notifierbox.h
        modificationcommand.h)

target_sources(
        myshoot
        PRIVATE buttonhandler.cpp
        colordot.cpp
        capturebutton.cpp
        capturetoolbutton.cpp
        capturewidget.cpp
        hexcolorpicker.cpp
        hovereventfilter.cpp
        overlaymessage.cpp
        notifierbox.cpp
        selectionwidget.cpp
        magnifierwidget.cpp
        modificationcommand.cpp)

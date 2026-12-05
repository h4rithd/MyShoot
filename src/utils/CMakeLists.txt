target_sources(
  myshoot
  PRIVATE abstractlogger.h
          screengrabber.h
          systemnotification.h
          valuehandler.h
          monitorpreview.h
          abstractlogger.cpp
          screengrabber.cpp
          monitorpreview.cpp
          confighandler.cpp
          systemnotification.cpp
          valuehandler.cpp
          screenshotsaver.cpp
          globalvalues.cpp
          desktopinfo.cpp
          pathinfo.cpp
          colorutils.cpp)

if(UNIX AND NOT APPLE)
  target_sources(myshoot PRIVATE request.h request.cpp)
endif()

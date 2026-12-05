target_sources(myshoot PRIVATE arrow/arrowtool.h arrow/arrowtool.cpp)
target_sources(myshoot PRIVATE pixelate/pixelatetool.h pixelate/pixelatetool.cpp)
target_sources(myshoot PRIVATE circlecount/circlecounttool.h circlecount/circlecounttool.cpp)
target_sources(myshoot PRIVATE rectangle/rectangletool.h rectangle/rectangletool.cpp)
target_sources(myshoot PRIVATE accept/accepttool.h accept/accepttool.cpp)
target_sources(myshoot PRIVATE invert/inverttool.h invert/inverttool.cpp)
target_sources(myshoot PRIVATE selection/selectiontool.h selection/selectiontool.cpp)
target_sources(
  myshoot
  PRIVATE text/textconfig.h
          text/texttool.h
          text/textwidget.h
          text/textconfig.cpp
          text/texttool.cpp
          text/textwidget.cpp)
target_sources(
  myshoot
  PRIVATE abstractactiontool.cpp
          abstractpathtool.cpp
          abstracttwopointtool.cpp
          capturecontext.cpp
          toolfactory.cpp
          abstractactiontool.h
          abstractpathtool.h
          abstracttwopointtool.h
          capturetool.h
          toolfactory.h)

from xml.dom import Node
from xml.dom.minidom import Document, Element, parseString
from xml.parsers.expat import ExpatError

from .exceptions import InvalidFormatError
from .options import Options

GPX_NAMESPACES = frozenset(
    {
        "http://www.topografix.com/GPX/1/1",
        "http://www.topografix.com/GPX/1/0",
    }
)

TRACK_POINT_EXT_NAMESPACES = frozenset(
    {
        "http://www.garmin.com/xmlschemas/TrackPointExtension/v1",
        "http://www.garmin.com/xmlschemas/TrackPointExtension/v2",
    }
)

GARMIN_POWER_NAMESPACE = "http://www.garmin.com/xmlschemas/PowerExtension/v1"
GARMIN_VENDOR_NAMESPACE = "http://www.garmin.com/xmlschemas/GpxExtensions/v3"
CLUETRUST_NAMESPACE = "http://www.cluetrust.com/XML/GPXDATA/1/0"

SENSOR_TPX_NAMES = frozenset({"depth", "speed", "course", "bearing"})
SENSOR_CLUETRUST_NAMES = frozenset({"distance", "speed", "seaLevelPressure"})


class Cleaner:
    def clean(self, gpx_data: bytes, options: Options) -> bytes:
        if not options.should_clean():
            return gpx_data

        try:
            document: Document = parseString(gpx_data)
        except (ExpatError, ValueError) as exc:
            raise InvalidFormatError("Failed to parse GPX XML for cleaning.") from exc

        if document.documentElement is None:
            raise InvalidFormatError("Failed to parse GPX XML for cleaning.")

        extensions = [
            element
            for element in document.getElementsByTagName("*")
            if self._is_extensions_element(element)
        ]

        for extension in extensions:
            if extension.parentNode is None:
                continue

            if options.strip_extensions:
                extension.parentNode.removeChild(extension)
                extension.unlink()
                continue

            self._clean_extension_node(extension, options)
            if not self._has_meaningful_content(extension):
                extension.parentNode.removeChild(extension)
                extension.unlink()

        return document.toxml(encoding="utf-8")

    def _clean_extension_node(self, container: Element, options: Options) -> None:
        children = [
            child for child in container.childNodes if child.nodeType == Node.ELEMENT_NODE
        ]

        for child in children:
            if self._should_remove_element(child, options):
                container.removeChild(child)
                child.unlink()
                continue

            self._clean_extension_node(child, options)

            if self._is_wrapper_extension(child) and not self._has_meaningful_content(child):
                container.removeChild(child)
                child.unlink()

    def _should_remove_element(self, element: Element, options: Options) -> bool:
        ns = element.namespaceURI or ""
        name = element.localName or element.tagName

        if options.remove_vendor_metadata and ns == GARMIN_VENDOR_NAMESPACE:
            return True

        if options.remove_heart_rate:
            if ns in TRACK_POINT_EXT_NAMESPACES and name == "hr":
                return True
            if ns == CLUETRUST_NAMESPACE and name == "hr":
                return True

        if options.remove_cadence:
            if ns in TRACK_POINT_EXT_NAMESPACES and name == "cad":
                return True
            if ns == CLUETRUST_NAMESPACE and name == "cadence":
                return True

        if options.remove_power:
            if ns == GARMIN_POWER_NAMESPACE and name == "PowerInWatts":
                return True
            if self._is_direct_power_element(element):
                return True

        if options.remove_temperature:
            if ns in TRACK_POINT_EXT_NAMESPACES and name in ("atemp", "wtemp"):
                return True
            if ns == CLUETRUST_NAMESPACE and name == "temp":
                return True

        if options.remove_sensors:
            if ns in TRACK_POINT_EXT_NAMESPACES and name in SENSOR_TPX_NAMES:
                return True
            if ns == CLUETRUST_NAMESPACE and name in SENSOR_CLUETRUST_NAMES:
                return True

        return False

    def _is_extensions_element(self, element: Element) -> bool:
        if (element.localName or "") != "extensions":
            return False

        ns = element.namespaceURI or ""
        return ns == "" or ns in GPX_NAMESPACES

    def _is_wrapper_extension(self, element: Element) -> bool:
        ns = element.namespaceURI or ""
        name = element.localName or ""
        return ns in TRACK_POINT_EXT_NAMESPACES and name == "TrackPointExtension"

    def _is_direct_power_element(self, element: Element) -> bool:
        ns = element.namespaceURI or ""
        name = element.localName or ""

        if name != "power":
            return False

        if ns != "" and ns not in GPX_NAMESPACES:
            return False

        parent = element.parentNode
        return (
            parent is not None
            and parent.nodeType == Node.ELEMENT_NODE
            and self._is_extensions_element(parent)
        )

    def _has_meaningful_content(self, node: Node) -> bool:
        for child in node.childNodes:
            if child.nodeType == Node.ELEMENT_NODE:
                return True
            if child.nodeType == Node.TEXT_NODE and (child.nodeValue or "").strip() != "":
                return True

        return False
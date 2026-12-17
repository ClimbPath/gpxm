import { InvalidFormatError } from './exceptions.js';

const GPX_NAMESPACES = new Set([
    'http://www.topografix.com/GPX/1/1',
    'http://www.topografix.com/GPX/1/0',
]);

const TRACK_POINT_EXT_NAMESPACES = new Set([
    'http://www.garmin.com/xmlschemas/TrackPointExtension/v1',
    'http://www.garmin.com/xmlschemas/TrackPointExtension/v2',
]);

const GARMIN_POWER_NAMESPACE = 'http://www.garmin.com/xmlschemas/PowerExtension/v1';
const GARMIN_VENDOR_NAMESPACE = 'http://www.garmin.com/xmlschemas/GpxExtensions/v3';
const CLUETRUST_NAMESPACE = 'http://www.cluetrust.com/XML/GPXDATA/1/0';

const SENSOR_TPX_NAMES = new Set(['depth', 'speed', 'course', 'bearing']);
const SENSOR_CLUETRUST_NAMES = new Set(['distance', 'speed', 'seaLevelPressure']);

const ELEMENT_NODE = 1;
const TEXT_NODE = 3;

export class Cleaner {
    clean(gpxData, options) {
        if (!options || !options.shouldClean()) {
            return gpxData;
        }

        if (typeof DOMParser !== 'function' || typeof XMLSerializer !== 'function') {
            throw new InvalidFormatError('DOMParser and XMLSerializer APIs are not available in this environment.');
        }

        const parser = new DOMParser();
        const document = parser.parseFromString(gpxData, 'application/xml');

        if (!document || !document.documentElement || document.getElementsByTagName('parsererror').length > 0) {
            throw new InvalidFormatError('Failed to parse GPX XML for cleaning.');
        }

        const elements = document.getElementsByTagName('*');
        const extensions = [];
        for (let i = 0; i < elements.length; i++) {
            const element = elements[i];
            if (this.isExtensionsElement(element)) {
                extensions.push(element);
            }
        }

        for (const extension of extensions) {
            if (!extension.parentNode) {
                continue;
            }

            if (options.stripExtensions) {
                extension.parentNode.removeChild(extension);
                continue;
            }

            this.cleanExtensionNode(extension, options);
            if (!this.hasMeaningfulContent(extension)) {
                extension.parentNode.removeChild(extension);
            }
        }

        const serializer = new XMLSerializer();
        return serializer.serializeToString(document);
    }

    cleanExtensionNode(container, options) {
        const children = [];
        for (let i = 0; i < container.childNodes.length; i++) {
            const child = container.childNodes[i];
            if (child.nodeType === ELEMENT_NODE) {
                children.push(child);
            }
        }

        for (const child of children) {
            if (this.shouldRemoveElement(child, options)) {
                container.removeChild(child);
                continue;
            }

            this.cleanExtensionNode(child, options);

            if (this.isWrapperExtension(child) && !this.hasMeaningfulContent(child)) {
                container.removeChild(child);
            }
        }
    }

    shouldRemoveElement(element, options) {
        const ns = element.namespaceURI ?? '';
        const name = element.localName ?? element.nodeName;

        if (options.removeVendorMetadata && ns === GARMIN_VENDOR_NAMESPACE) {
            return true;
        }

        if (options.removeHeartRate) {
            if (TRACK_POINT_EXT_NAMESPACES.has(ns) && name === 'hr') {
                return true;
            }
            if (ns === CLUETRUST_NAMESPACE && name === 'hr') {
                return true;
            }
        }

        if (options.removeCadence) {
            if (TRACK_POINT_EXT_NAMESPACES.has(ns) && name === 'cad') {
                return true;
            }
            if (ns === CLUETRUST_NAMESPACE && name === 'cadence') {
                return true;
            }
        }

        if (options.removePower) {
            if (ns === GARMIN_POWER_NAMESPACE && name === 'PowerInWatts') {
                return true;
            }
            if (this.isDirectPowerElement(element)) {
                return true;
            }
        }

        if (options.removeTemperature) {
            if (TRACK_POINT_EXT_NAMESPACES.has(ns) && (name === 'atemp' || name === 'wtemp')) {
                return true;
            }
            if (ns === CLUETRUST_NAMESPACE && name === 'temp') {
                return true;
            }
        }

        if (options.removeSensors) {
            if (TRACK_POINT_EXT_NAMESPACES.has(ns) && SENSOR_TPX_NAMES.has(name)) {
                return true;
            }
            if (ns === CLUETRUST_NAMESPACE && SENSOR_CLUETRUST_NAMES.has(name)) {
                return true;
            }
        }

        return false;
    }

    isExtensionsElement(element) {
        if ((element.localName ?? '') !== 'extensions') {
            return false;
        }

        const ns = element.namespaceURI ?? '';
        return ns === '' || GPX_NAMESPACES.has(ns);
    }

    isWrapperExtension(element) {
        const ns = element.namespaceURI ?? '';
        const name = element.localName ?? '';

        return TRACK_POINT_EXT_NAMESPACES.has(ns) && name === 'TrackPointExtension';
    }

    isDirectPowerElement(element) {
        const ns = element.namespaceURI ?? '';
        const name = element.localName ?? '';

        if (name !== 'power') {
            return false;
        }

        if (ns !== '' && !GPX_NAMESPACES.has(ns)) {
            return false;
        }

        const parent = element.parentNode;
        return parent !== null && parent.nodeType === ELEMENT_NODE && this.isExtensionsElement(parent);
    }

    hasMeaningfulContent(node) {
        for (let i = 0; i < node.childNodes.length; i++) {
            const child = node.childNodes[i];
            if (child.nodeType === ELEMENT_NODE) {
                return true;
            }
            if (child.nodeType === TEXT_NODE && (child.nodeValue ?? '').trim() !== '') {
                return true;
            }
        }

        return false;
    }
}
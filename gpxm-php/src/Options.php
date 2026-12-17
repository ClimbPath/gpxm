<?php

declare(strict_types=1);

namespace GPXM;

final class Options
{
    public bool $clean = false;
    public bool $stripExtensions = false;
    public bool $removeHeartRate = false;
    public bool $removeCadence = false;
    public bool $removePower = false;
    public bool $removeTemperature = false;
    public bool $removeSensors = false;
    public bool $removeVendorMetadata = false;

    public static function preserve(): self
    {
        return new self();
    }

    public static function clean(): self
    {
        $options = new self();
        $options->clean = true;
        $options->removeHeartRate = true;
        $options->removeCadence = true;
        $options->removePower = true;
        $options->removeTemperature = true;
        $options->removeSensors = true;
        return $options;
    }

    public static function stripExtensions(): self
    {
        $options = new self();
        $options->clean = true;
        $options->stripExtensions = true;
        return $options;
    }

    public function shouldClean(): bool
    {
        return $this->clean
            || $this->stripExtensions
            || $this->removeHeartRate
            || $this->removeCadence
            || $this->removePower
            || $this->removeTemperature
            || $this->removeSensors
            || $this->removeVendorMetadata;
    }
}
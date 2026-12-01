import { createFileRoute } from "@tanstack/react-router"
import { EndStepPage } from "@/features/end-step/end-step-page"

export const Route = createFileRoute("/end-step")({ component: EndStepPage })
